//! Managed lifecycle through real HTTP, independently provisioned work owners.
use super::*;
use clinkz_wot_servient_finite::consumer::{
    ConsumedThing, ConsumerKeySpec, ConsumerOwner, ConsumerThingKey,
};

struct PeerPolicy {
    allowed: Vec<String>,
}
impl ConsumerAccessService for PeerPolicy {
    fn qualification_revision(&self) -> u64 {
        0
    }
    fn authorize(&self, _: BindingRegistrationIdentity, target: &str, _: Operation) -> CoreResult<()> {
        if self.allowed.iter().any(|allowed| allowed == target) {
            Ok(())
        } else {
            Err(denied())
        }
    }
    fn authorize_instance(
        &self,
        consumer: &ConsumerInstanceRef,
        id: BindingRegistrationIdentity,
        target: &str,
        operation: Operation,
    ) -> CoreResult<()> {
        assert!(
            !target.contains('{'),
            "policy must receive the resolved destination"
        );
        if !consumer.is_current() {
            return Err(CoreError::StaleHandle(ErrorContext::new(
                ErrorPhase::Admission,
                RetryClass::Never,
            )));
        }
        self.authorize(id, target, operation)
    }
    fn retained_bytes(&self) -> u64 {
        8192
    }
    fn work(&self) -> u64 {
        32
    }
}

fn binding_for_peers(
    definition: &Arc<ConsumerDefinition>,
    account: &Arc<HostResourceAccounts>,
    peers: &[&Peer],
) -> ConsumerBinding {
    let execution = cleartext_execution(definition, account);
    let access = ConsumerServiceOwner::retain_access(
        Arc::new(PeerPolicy {
            allowed: peers
                .iter()
                .map(|p| format!("http://{}/v/x?q=q", p.address))
                .collect(),
        }),
        account,
    )
    .unwrap_or_else(|_| panic!());
    let binding = execution
        .install_with_access(definition, definition.binding(), &access, account.clone())
        .unwrap();
    assert!(Arc::ptr_eq(binding.definition(), definition));
    binding
}

fn admit_thing(
    owner: &ConsumerOwner,
    id: &str,
    definition: &Arc<ConsumerDefinition>,
    account: &Arc<HostResourceAccounts>,
    peers: &[&Peer],
) -> ConsumedThing {
    let binding = binding_for_peers(definition, account, peers);
    owner
        .admit_bindings(
            ConsumerKeySpec::PublicId(id),
            vec![binding],
            vec![],
            &mut work(),
        )
        .unwrap_or_else(|e| panic!("{:?}", e.error()))
}

fn replace_thing(
    owner: &ConsumerOwner,
    key: &ConsumerThingKey,
    definition: &Arc<ConsumerDefinition>,
    account: &Arc<HostResourceAccounts>,
    peers: &[&Peer],
) -> ConsumedThing {
    let binding = binding_for_peers(definition, account, peers);
    owner
        .replace_bindings(key, vec![binding], vec![], &mut work())
        .unwrap_or_else(|e| panic!("{:?}", e.error()))
}

fn id_key(id: &str) -> ConsumerThingKey {
    ConsumerThingKey::public_id(id).unwrap()
}

fn read_thing(thing: &ConsumedThing, calls: &ConsumerCalls, peer: &Peer) -> CoreResult<ConsumerCall> {
    let port = peer.address.port().to_string();
    thing.read_property_with_variables(
        calls,
        "level",
        &[("port", &port), ("item", "x"), ("q", "q")],
        Deadline::NONE,
        now(0),
    )
}

async fn closed(peer: &Peer) {
    let stop = Instant::now() + Duration::from_secs(5);
    while peer.closed.load(Ordering::Acquire) == 0 {
        assert!(
            Instant::now() < stop,
            "original native socket did not retire"
        );
        // Observe only the peer, never manufacture another Engine progress turn.
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

#[test]
fn admission_refusal_preserves_capacity_and_removal_releases_it() {
    io().block_on(async {
        let peer = Peer::new();
        let backing = bank();
        let definition = definition(&dynamic_td(false), &backing).unwrap();
        let owner = ConsumerOwner::try_new(backing.clone(), 1).unwrap();
        let account = limited_bank(1);

        let before = backing
            .account(ResourceKind::EngineLiveBytesGlobalMax)
            .used();
        let binding = binding_for_peers(&definition, &account, &[&peer]);
        let refused = owner
            .admit_bindings(
                ConsumerKeySpec::PublicId("urn:managed:0"),
                vec![binding],
                vec![],
                &mut WorkBudget::new(),
            )
            .err()
            .expect("admission needs work credit");
        let (bindings, _) = refused.into_parts();
        let mut no_retirement_credit =
            WorkBudget::new().with_remaining(WorkClass::QueueOperations, 10000);
        let refused = owner
            .admit_bindings(
                ConsumerKeySpec::PublicId("urn:managed:0"),
                bindings,
                vec![],
                &mut no_retirement_credit,
            )
            .err()
            .expect("admission must prepay retirement");
        let (bindings, _) = refused.into_parts();
        assert!(owner.list().unwrap().is_empty());
        assert_eq!(
            backing
                .account(ResourceKind::EngineLiveBytesGlobalMax)
                .used(),
            before
        );

        let first = owner
            .admit_bindings(
                ConsumerKeySpec::PublicId("urn:managed:0"),
                bindings,
                vec![],
                &mut work(),
            )
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        let second_binding = binding_for_peers(&definition, &account, &[&peer]);
        let refused = owner
            .admit_bindings(
                ConsumerKeySpec::PublicId("urn:managed:1"),
                vec![second_binding],
                vec![],
                &mut work(),
            )
            .err()
            .expect("max_things limit is enforced");
        assert!(matches!(
            refused.error().error(),
            CoreError::Backpressure(_)
        ));
        let (second_bindings, _) = refused.into_parts();
        assert!(first.is_current());
        assert!(matches!(
            owner.remove(first.key(), &mut WorkBudget::new()),
            Err(CoreError::Backpressure(_))
        ));
        assert!(first.is_current(), "refused removal has no effect");
        owner.remove(first.key(), &mut work()).unwrap();
        assert!(!first.is_current());

        let second = owner
            .admit_bindings(
                ConsumerKeySpec::PublicId("urn:managed:1"),
                second_bindings,
                vec![],
                &mut work(),
            )
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        assert!(matches!(
            owner.remove_if_current(&first, &mut work()),
            Err(CoreError::StaleHandle(_))
        ));
        let capacity = limited_bank(1);
        let calls = ConsumerCalls::try_new(capacity.clone(), 1).unwrap();
        let mut call = read_thing(&second, &calls, &peer).unwrap();
        assert!(finish(&mut call).await.result().is_ok());
        drop((call, calls, first, second, owner, definition));
        for account in [&backing, &account, &capacity] {
            clean(account);
        }
    });
}

#[test]
fn managed_handle_drop_keeps_eight_registrations_usable_with_one_shared_call_slot() {
    io().block_on(async {
        let peer = Peer::new();
        let backing = bank();
        let definition = definition(&dynamic_td(false), &backing).unwrap();
        let owner = ConsumerOwner::try_new(backing.clone(), 8).unwrap();
        let accounts: Vec<_> = (0..8).map(|_| limited_bank(1)).collect();
        let mut keys = Vec::new();
        let mut identities = Vec::new();
        for (slot, account) in accounts.iter().enumerate() {
            let id = format!("urn:managed:{slot}");
            let view = admit_thing(&owner, &id, &definition, account, &[&peer]);
            keys.push(view.key().clone());
            identities.push(view.consumer());
            drop(view); // passive drop of the sole initial view
            assert_eq!(
                outstanding(account),
                0,
                "registration prepays no idle calls"
            );
        }
        let work_bank = limited_bank(1);
        let calls = ConsumerCalls::try_new(work_bank.clone(), 1).unwrap();
        for (key, identity) in keys.iter().zip(&identities) {
            let recovered = owner.get(key).unwrap();
            assert!(recovered.is_current());
            let mut call = read_thing(&recovered, &calls, &peer).unwrap();
            let result = finish(&mut call).await;
            assert_eq!(result.consumer(), identity);
            assert_eq!(result.result().unwrap().data().unwrap().body, b"7");
            drop((result, call, recovered));
            assert!(calls.is_idle());
        }
        let other_bank = limited_bank(1);
        let other = ConsumerCalls::try_new(other_bank.clone(), 1).unwrap();
        drop(calls); // capacity loss does not remove managed registrations
        let recovered0 = owner.get(&keys[0]).unwrap();
        let mut call = read_thing(&recovered0, &other, &peer).unwrap();
        let result = finish(&mut call).await;
        assert_eq!(result.consumer(), &identities[0]);
        drop((call, result));
        assert_eq!(peer.count(), 9);
        owner.begin_close();
        assert!(!recovered0.is_current());
        assert!(identities.iter().all(|id| !id.is_current()));
        assert!(matches!(
            read_thing(&recovered0, &other, &peer),
            Err(CoreError::StaleHandle(_))
        ));
        // Retained stale view keeps funded tombstone header, not permission.
        assert_ne!(
            accounts[0]
                .account(ResourceKind::EngineLiveBytesGlobalMax)
                .used(),
            0
        );
        drop((recovered0, keys, identities, owner, other, definition));
        for account in accounts.iter().chain([&backing, &work_bank, &other_bank]) {
            clean(account);
        }
    });
}

#[test]
fn atomic_thing_replacement_fences_incumbent_and_retains_in_flight_authority() {
    io().block_on(async {
        let (a, b) = (Peer::new(), Peer::new());
        let backing = bank();
        let definition = definition(&dynamic_td(false), &backing).unwrap();
        let owner = ConsumerOwner::try_new(backing.clone(), 1).unwrap();
        let account = limited_bank(2);
        let old = admit_thing(&owner, "urn:managed:0", &definition, &account, &[&a, &b]);
        let key = old.key().clone();
        let work_bank = limited_bank(2);
        let calls = ConsumerCalls::try_new(work_bank.clone(), 1).unwrap();
        a.paused.store(true, Ordering::Release);
        let mut call = read_thing(&old, &calls, &a).unwrap();
        received(&a, &mut call).await;

        let next_binding = binding_for_peers(&definition, &account, &[&b]);
        let new = owner
            .replace_bindings_if_current(&old, vec![next_binding], vec![], &mut work())
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        assert!(!old.is_current() && new.is_current());
        assert_eq!(new.consumer().slot().generation().get(), 2);
        assert!(matches!(
            owner.remove_if_current(&old, &mut work()),
            Err(CoreError::StaleHandle(_))
        ));
        assert!(matches!(
            read_thing(&old, &calls, &b),
            Err(CoreError::StaleHandle(_))
        ));
        let retired = finish(&mut call).await;
        assert_eq!(retired.consumer(), &old.consumer());
        assert!(matches!(retired.result(), Err(CoreError::StaleHandle(_))));
        closed(&a).await;
        drop((retired, call));

        let mut call = read_thing(&new, &calls, &b).unwrap();
        let retained = finish(&mut call).await;
        owner.remove_if_current(&new, &mut work()).unwrap();
        assert!(!new.is_current());
        assert!(matches!(owner.get(&key), Err(CoreError::NotFound(_))));
        assert_eq!(retained.consumer(), &new.consumer());
        assert_eq!(retained.result().unwrap().data().unwrap().body, b"7");
        assert_eq!(
            outstanding(&account),
            1,
            "settlement retains its original quota"
        );
        drop((retained, call, calls, old, new, owner, definition));
        for account in [&backing, &account, &work_bank] {
            clean(account);
        }
    });
}

#[test]
fn silent_peer_removal_fences_without_a_wake_and_keeps_funded_cleanup_reachable() {
    io().block_on(async {
        let peer = Peer::new();
        peer.paused.store(true, Ordering::Release);
        let backing = bank();
        let definition = definition(&dynamic_td(false), &backing).unwrap();
        let owner = ConsumerOwner::try_new(backing.clone(), 1).unwrap();
        let account = limited_bank(1);
        let view = admit_thing(&owner, "urn:managed:0", &definition, &account, &[&peer]);
        let work_bank = limited_bank(1);
        let calls = ConsumerCalls::try_new(work_bank.clone(), 1).unwrap();
        let mut call = read_thing(&view, &calls, &peer).unwrap();
        received(&peer, &mut call).await;
        let wakes = Arc::new(ProgressWake(std::sync::atomic::AtomicUsize::new(0)));
        let waker = Waker::from(wakes.clone());
        let mut driver = Context::from_waker(&waker);
        assert!(call.poll(&mut driver, now(0)).is_pending());
        wakes.0.store(0, Ordering::Release);
        owner.remove_if_current(&view, &mut work()).unwrap();
        assert_eq!(wakes.0.load(Ordering::Acquire), 0);
        assert!(matches!(
            read_thing(&view, &calls, &peer),
            Err(CoreError::StaleHandle(_))
        ));
        assert!(!calls.is_idle());
        assert_eq!((outstanding(&account), outstanding(&work_bank)), (1, 1));
        assert_eq!(
            peer.closed.load(Ordering::Acquire),
            0,
            "removal is not drain"
        );
        // The application supplies this lifecycle turn; no peer response occurs.
        calls.step(&mut driver, now(0)).unwrap();
        let Poll::Ready(Ok(result)) = call.poll(&mut driver, now(0)) else {
            panic!("funded original cleanup was not reachable");
        };
        assert!(matches!(result.result(), Err(CoreError::StaleHandle(_))));
        assert_eq!(result.consumer(), &view.consumer());
        closed(&peer).await;
        assert_eq!(outstanding(&account), 1);
        drop((result, call, calls, view, owner, definition));
        for account in [&backing, &account, &work_bank] {
            clean(account);
        }
    });
}

#[test]
fn abandoned_a_is_locally_disposed_with_active_or_settled_b_in_both_loss_orders() {
    io().block_on(async {
        for settled_b in [false, true] {
            for abandon_first in [false, true] {
                let (a, b) = (Peer::new(), Peer::new());
                a.paused.store(true, Ordering::Release);
                b.paused.store(!settled_b, Ordering::Release);
                let backing = bank();
                let da = definition(&dynamic_td(false), &backing).unwrap();
                let db = definition(&dynamic_td(false), &backing).unwrap();
                let owner = ConsumerOwner::try_new(backing.clone(), 2).unwrap();
                let (ba, bb, capacity) = (limited_bank(1), limited_bank(1), limited_bank(2));
                let va = admit_thing(&owner, "urn:managed:0", &da, &ba, &[&a]);
                let vb = admit_thing(&owner, "urn:managed:1", &db, &bb, &[&b]);
                let calls = ConsumerCalls::try_new(capacity.clone(), 2).unwrap();
                let mut ca = read_thing(&va, &calls, &a).unwrap();
                let mut cb = read_thing(&vb, &calls, &b).unwrap();
                received(&a, &mut ca).await;
                let retained_b = if settled_b {
                    Some(finish(&mut cb).await)
                } else {
                    received(&b, &mut cb).await;
                    None
                };
                owner.remove_if_current(&va, &mut work()).unwrap();
                if abandon_first {
                    drop(ca);
                    drop(calls);
                } else {
                    drop(calls);
                    drop(ca);
                }
                closed(&a).await;
                assert_eq!(outstanding(&ba), 0, "B must not retain abandoned A");
                assert_eq!(outstanding(&capacity), 1);
                if let Some(result) = &retained_b {
                    assert_eq!(result.result().unwrap().data().unwrap().body, b"7");
                } else {
                    assert_eq!(b.closed.load(Ordering::Acquire), 0);
                    let result = finish(&mut cb).await;
                    assert!(matches!(result.result(), Err(CoreError::StaleHandle(_))));
                    assert_eq!(result.consumer(), &vb.consumer());
                    closed(&b).await;
                    drop(result);
                }
                assert!(
                    vb.is_current(),
                    "work loss does not remove the managed instance"
                );
                drop((cb, retained_b, va, vb, owner, da, db));
                for account in [&backing, &ba, &bb, &capacity] {
                    clean(account);
                }
            }
        }
    });
}

#[test]
fn owner_drop_fences_views_while_original_calls_still_have_their_own_progress() {
    io().block_on(async {
        let peer = Peer::new();
        peer.paused.store(true, Ordering::Release);
        let backing = bank();
        let definition = definition(&dynamic_td(false), &backing).unwrap();
        let owner = ConsumerOwner::try_new(backing.clone(), 1).unwrap();
        let account = limited_bank(1);
        let view = admit_thing(&owner, "urn:managed:0", &definition, &account, &[&peer]);
        let capacity = limited_bank(1);
        let calls = ConsumerCalls::try_new(capacity.clone(), 1).unwrap();
        let mut call = read_thing(&view, &calls, &peer).unwrap();
        received(&peer, &mut call).await;
        drop(owner);
        assert!(!view.is_current());
        let result = finish(&mut call).await;
        assert_eq!(result.consumer(), &view.consumer());
        assert!(matches!(result.result(), Err(CoreError::StaleHandle(_))));
        closed(&peer).await;
        drop((call, result, calls, view, definition));
        for account in [&backing, &account, &capacity] {
            clean(account);
        }
    });
}

#[test]
fn td_id_alone_recovers_read_and_targeted_removal_after_every_thing_view_is_dropped() {
    io().block_on(async {
        let peer = Peer::new();
        let backing = bank();
        let mut source = dynamic_td(false);
        source["id"] = json!("urn:pump:primary");
        let definition = definition(&source, &backing).unwrap();
        let id = "urn:pump:primary";
        let key = id_key(id);
        let owner = ConsumerOwner::try_new(backing.clone(), 1).unwrap();
        let account = limited_bank(1);
        drop(admit_thing(&owner, id, &definition, &account, &[&peer]));
        // No Thing snapshot, association view, internal slot or external handle
        // table is kept. The library's own owner resolves every operation.
        let capacity = limited_bank(1);
        let calls = ConsumerCalls::try_new(capacity.clone(), 1).unwrap();
        assert!(matches!(
            owner.get(&id_key("urn:pump:missing")),
            Err(CoreError::NotFound(_))
        ));
        assert_eq!(peer.count(), 0);
        let recovered = owner.get(&key).unwrap();
        let mut call = read_thing(&recovered, &calls, &peer).unwrap();
        assert_eq!(
            finish(&mut call)
                .await
                .result()
                .unwrap()
                .data()
                .unwrap()
                .body,
            b"7"
        );
        drop((call, recovered));
        owner.remove(&key, &mut work()).unwrap();
        assert!(matches!(owner.get(&key), Err(CoreError::NotFound(_))));
        drop((owner, calls, definition));
        for account in [&backing, &account, &capacity] {
            clean(account);
        }
    });
}

#[test]
fn same_id_recreation_does_not_retarget_old_calls_or_views() {
    io().block_on(async {
        let (a, b) = (Peer::new(), Peer::new());
        a.paused.store(true, Ordering::Release);
        let backing = bank();
        let first_definition = definition(&dynamic_td(false), &backing).unwrap();
        let next_definition = definition(&dynamic_td(false), &backing).unwrap();
        let owner = ConsumerOwner::try_new(backing.clone(), 1).unwrap();
        let id = "urn:pump";
        let key = id_key(id);
        let (first_bank, next_bank, capacity) = (limited_bank(1), limited_bank(1), limited_bank(2));
        let first = admit_thing(&owner, id, &first_definition, &first_bank, &[&a]);
        let calls = ConsumerCalls::try_new(capacity.clone(), 2).unwrap();
        let mut old = read_thing(&first, &calls, &a).unwrap();
        received(&a, &mut old).await;
        owner.remove(&key, &mut work()).unwrap();
        let next = admit_thing(&owner, id, &next_definition, &next_bank, &[&b]);
        assert_ne!(next.consumer(), first.consumer());
        assert!(matches!(
            owner.remove_if_current(&first, &mut work()),
            Err(CoreError::StaleHandle(_))
        ));
        assert!(matches!(
            read_thing(&first, &calls, &b),
            Err(CoreError::StaleHandle(_))
        ));
        let mut new = read_thing(&next, &calls, &b).unwrap();
        let retained = finish(&mut new).await;
        assert!(retained.result().is_ok());
        let retired = finish(&mut old).await;
        assert!(matches!(retired.result(), Err(CoreError::StaleHandle(_))));
        assert_eq!(retired.consumer(), &first.consumer());
        closed(&a).await;
        drop((retired, old));
        assert_eq!(
            (
                outstanding(&first_bank),
                outstanding(&next_bank),
                outstanding(&capacity)
            ),
            (0, 1, 1)
        );
        assert!(next.is_current());
        assert_eq!(retained.consumer(), &next.consumer());
        owner.remove(&key, &mut work()).unwrap();
        assert!(
            retained.result().is_ok(),
            "returned results retain original evidence"
        );
        drop((
            retained,
            new,
            first,
            next,
            owner,
            calls,
            first_definition,
            next_definition,
        ));
        for account in [&backing, &first_bank, &next_bank, &capacity] {
            clean(account);
        }
    });
}

#[test]
fn real_http_scoped_lookup_finds_original_mapping_at_different_populations() {
    io().block_on(async {
        for population in [32, 256] {
            let peer = Peer::new();
            let backing = bank();
            let definition = definition(&dynamic_td(false), &backing).unwrap();
            let owner = ConsumerOwner::try_new(backing.clone(), 1_000_000).unwrap();
            let account = limited_bank(1);
            let key_str = |i| format!("urn:factory:meter:{i:08}");
            for i in (0..population).rev() {
                drop(admit_thing(&owner, &key_str(i), &definition, &account, &[&peer]));
            }
            let target = id_key(&key_str(population / 2));
            let removed = id_key(&key_str(population / 4));
            owner.remove(&removed, &mut work()).unwrap();
            assert!(matches!(owner.get(&removed), Err(CoreError::NotFound(_))));
            let capacity = limited_bank(1);
            let calls = ConsumerCalls::try_new(capacity.clone(), 1).unwrap();
            for idx in [0, population / 2, population - 1] {
                let recovered = owner.get(&id_key(&key_str(idx))).unwrap();
                let mut call = read_thing(&recovered, &calls, &peer).unwrap();
                assert_eq!(
                    finish(&mut call)
                        .await
                        .result()
                        .unwrap()
                        .data()
                        .unwrap()
                        .body,
                    b"7"
                );
                drop((call, recovered));
            }
            assert!(owner.get(&target).unwrap().is_current());
            assert_eq!(peer.count(), 3);
            drop((calls, owner, definition));
            for account in [&backing, &account, &capacity] {
                clean(account);
            }
        }
    });
}

#[test]
fn real_http_mixed_removal_recreation_and_replacement_preserves_original_work() {
    io().block_on(async {
        let (a, b) = (Peer::new(), Peer::new());
        a.paused.store(true, Ordering::Release);
        let backing = bank();
        let da = definition(&dynamic_td(false), &backing).unwrap();
        let db = definition(&dynamic_td(false), &backing).unwrap();
        let owner = ConsumerOwner::try_new(backing.clone(), 1_000_000).unwrap();
        let account = limited_bank(2);
        for i in 0..128 {
            drop(admit_thing(
                &owner,
                &format!("urn:mixed:{i:05}"),
                &da,
                &account,
                &[&a],
            ));
        }
        let id = "urn:mixed:00064";
        let key = id_key(id);
        let capacity = limited_bank(2);
        let calls = ConsumerCalls::try_new(capacity.clone(), 2).unwrap();
        for _ in 0..12 {
            let original = owner.get(&key).unwrap();
            let closed_before = a.closed.load(Ordering::Acquire);
            let received_before = a.count();
            let mut old = read_thing(&original, &calls, &a).unwrap();
            let stop = Instant::now() + Duration::from_secs(5);
            while a.count() == received_before {
                assert!(old.poll(&mut cx(), now(0)).is_pending());
                assert!(Instant::now() < stop, "no new HTTP request");
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            let current = replace_thing(&owner, &key, &db, &account, &[&b]);
            assert!(!original.is_current() && current.is_current());
            assert_ne!(original.consumer(), current.consumer());
            let mut new = read_thing(&current, &calls, &b).unwrap();
            let retained = finish(&mut new).await;
            assert!(retained.result().is_ok());
            let retired = finish(&mut old).await;
            assert_eq!(retired.consumer(), &original.consumer());
            assert!(matches!(retired.result(), Err(CoreError::StaleHandle(_))));
            let stop = Instant::now() + Duration::from_secs(5);
            while a.closed.load(Ordering::Acquire) == closed_before {
                assert!(Instant::now() < stop);
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            drop((retired, old));
            assert_eq!((outstanding(&account), outstanding(&capacity)), (1, 1));
            // Replace back to peer `a` while retained result stays owned.
            drop(replace_thing(&owner, &key, &da, &account, &[&a]));
            assert!(retained.result().is_ok());
            drop((new, retained, original, current));
            assert!(calls.is_idle());
        }
        assert_eq!((a.count(), b.count()), (12, 12));
        drop((owner, calls, da, db));
        for account in [&backing, &account, &capacity] {
            clean(account);
        }
    });
}
