use super::*;
use clinkz_wot_core::execution::ValueValidator;
use std::sync::atomic::AtomicU64;

#[derive(Default)]
struct Declarations {
    data_bytes: AtomicU64,
    data_revision: AtomicU64,
    data_temporary: AtomicU64,
    body_limit: AtomicU64,
    validations: AtomicUsize,
    media: AtomicBool,
    unsupported: AtomicBool,
    native_bytes: AtomicU64,
    exchange_temporary: AtomicU64,
    native_identity: AtomicBool,
    native_operation: AtomicBool,
    access_bytes: AtomicU64,
    access_backing: AtomicU64,
    revision: AtomicU64,
    compile_change: AtomicBool,
    static_capability_change: AtomicBool,
    preparation_work: AtomicU64,
    selection_revision: AtomicU64,
    validation_change: AtomicBool,
    starts: AtomicUsize,
    drops: AtomicUsize,
    last_output: AtomicUsize,
}
struct OwnedData {
    inner: Arc<dyn ConsumerDataService>,
    backing: Vec<u8>,
    declarations: Arc<Declarations>,
    bank: Arc<HostResourceAccounts>,
}
impl ValueValidator for OwnedData {
    fn content_type(&self) -> &str {
        ConsumerDataService::content_type(self)
    }
    fn supports(&self, schema: &PreparedSchema) -> bool {
        ConsumerDataService::supports_schema(self, schema)
    }
    fn body_bytes(&self) -> usize {
        self.policy().body_bytes as usize
    }
    fn available(&self) -> bool {
        ConsumerDataService::availability(self).is_available()
    }
    fn validate(&self, s: &PreparedSchema, p: PayloadView<'_>) -> CoreResult<()> {
        self.declarations
            .validations
            .fetch_add(1, Ordering::Relaxed);
        let result = self.inner.action_validator().unwrap().validate(s, p);
        if p.body == b"24" {
            self.declarations
                .last_output
                .store(p.body.as_ptr() as usize, Ordering::Relaxed);
        }
        if p.body == b"24"
            && self
                .declarations
                .validation_change
                .swap(false, Ordering::Relaxed)
        {
            self.declarations
                .data_revision
                .fetch_add(1, Ordering::Relaxed);
        }
        result
    }
}
impl ConsumerDataService for OwnedData {
    fn action_validator(&self) -> Option<&dyn ValueValidator> {
        Some(self)
    }

    fn qualification_revision(&self) -> u64 {
        self.declarations.data_revision.load(Ordering::Relaxed) * 4
            + u64::from(self.declarations.media.load(Ordering::Relaxed)) * 2
            + u64::from(self.declarations.unsupported.load(Ordering::Relaxed))
    }

    fn content_type(&self) -> &str {
        if self.declarations.media.load(Ordering::Relaxed) {
            "text/plain"
        } else {
            self.inner.content_type()
        }
    }
    fn policy(&self) -> ConsumerDataPolicy {
        let mut p = self.inner.policy();
        p.retained_bytes +=
            self.backing.len() as u64 + self.declarations.data_bytes.load(Ordering::Relaxed);
        p.temporary_bytes += self.declarations.data_temporary.load(Ordering::Relaxed);
        let limit = self.declarations.body_limit.load(Ordering::Relaxed);
        if limit != 0 {
            p.body_bytes = limit;
        }
        p
    }
    fn availability(&self) -> ConsumerAvailability {
        self.inner.availability()
    }
    fn supports_schema(&self, s: &PreparedSchema) -> bool {
        !self.declarations.unsupported.load(Ordering::Relaxed) && self.inner.supports_schema(s)
    }
    fn validate(&self, s: &PreparedSchema, p: &Payload) -> CoreResult<()> {
        ValueValidator::validate(self, s, p.view())
    }
}
impl Drop for OwnedData {
    fn drop(&mut self) {
        assert!(
            self.bank
                .account(ResourceKind::EngineLiveBytesGlobalMax)
                .used()
                >= self.backing.len() as u64
        );
        self.declarations.drops.fetch_add(1, Ordering::Relaxed);
    }
}
struct OwnedAccess {
    inner: Arc<dyn ConsumerAccessService>,
    backing: Vec<u8>,
    declarations: Arc<Declarations>,
    bank: Arc<HostResourceAccounts>,
}
impl ConsumerAccessService for OwnedAccess {
    fn authorize(&self, _: BindingRegistrationIdentity, _: &str, _: Operation) -> CoreResult<()> {
        panic!("Action preparation and installation never ask for current permission");
    }
    fn supports_action_security(
        &self,
        identity: BindingRegistrationIdentity,
        operation: Operation,
        requirements: &clinkz_wot_core::security::SecurityRequirement,
    ) -> bool {
        self.inner
            .supports_action_security(identity, operation, requirements)
    }
    fn authorize_instance(
        &self,
        consumer: &ConsumerInstanceRef,
        id: BindingRegistrationIdentity,
        target: &str,
        op: Operation,
    ) -> CoreResult<()> {
        self.inner.authorize_instance(consumer, id, target, op)
    }
    fn qualification_revision(&self) -> u64 {
        self.declarations.revision.load(Ordering::Relaxed)
    }
    fn work(&self) -> u64 {
        self.inner.work()
    }
    fn retained_bytes(&self) -> u64 {
        self.inner.retained_bytes()
            + self.backing.len() as u64
            + self.declarations.access_bytes.load(Ordering::Relaxed)
            + self.declarations.access_backing.load(Ordering::Relaxed)
    }
}
impl Drop for OwnedAccess {
    fn drop(&mut self) {
        assert!(
            self.bank
                .account(ResourceKind::EngineLiveBytesGlobalMax)
                .used()
                >= self.backing.len() as u64
        );
        self.declarations.drops.fetch_add(1, Ordering::Relaxed);
    }
}
fn retained(
    b: &Arc<HostResourceAccounts>,
    declarations: &Arc<Declarations>,
    bytes: (usize, usize),
    policy: Arc<Policy>,
) -> RetainedConsumerServices {
    let actual = action_config().consumer_services();
    RetainedConsumerServices {
        data: ConsumerServiceOwner::retain_data(
            Arc::new(OwnedData {
                inner: actual.data,
                backing: vec![0; bytes.0],
                declarations: declarations.clone(),
                bank: b.clone(),
            }),
            b,
        )
        .ok()
        .unwrap(),
        access: ConsumerServiceOwner::retain_access(
            Arc::new(OwnedAccess {
                inner: Arc::new(Access(policy, actual.access)),
                backing: vec![0; bytes.1],
                declarations: declarations.clone(),
                bank: b.clone(),
            }),
            b,
        )
        .ok()
        .unwrap(),
    }
}
struct CountedPreparation {
    inner: HttpActionPreparation,
    count: Arc<AtomicUsize>,
    declarations: Arc<Declarations>,
}
impl ConsumerActionPreparation for CountedPreparation {
    fn binding(&self) -> BindingId {
        self.inner.binding()
    }
    fn bounds(&self) -> ConsumerPreparationBounds {
        let mut bounds = self.inner.bounds();
        bounds.work += self.declarations.preparation_work.load(Ordering::Relaxed);
        bounds
    }
    fn compile_action(
        &self,
        input: ConsumerActionPreparationInput<'_>,
    ) -> CoreResult<Option<Box<dyn ConsumerActionProgram>>> {
        self.count.fetch_add(1, Ordering::Relaxed);
        let result = self.inner.compile_action(input)?;
        if self
            .declarations
            .compile_change
            .swap(false, Ordering::Relaxed)
        {
            self.declarations
                .selection_revision
                .fetch_add(1, Ordering::Relaxed);
        }
        Ok(result)
    }
}

struct DeclaredExecutor {
    inner: HttpActionConsumer,
    declarations: Arc<Declarations>,
}
impl ConsumerActionExecutor for DeclaredExecutor {
    fn identity(&self) -> BindingRegistrationIdentity {
        if self.declarations.native_identity.load(Ordering::Relaxed) {
            definition_identity(999)
        } else {
            self.inner.identity()
        }
    }
    fn qualification_revision(&self) -> u64 {
        // The tests write at most one of these declarations at a time.
        self.declarations.native_bytes.load(Ordering::Relaxed)
            + self.declarations.exchange_temporary.load(Ordering::Relaxed)
            + u64::from(self.declarations.native_operation.load(Ordering::Relaxed))
    }
    fn qualify_action(
        &self,
        operation: &ConsumerActionOperation,
        requirements: ConsumerActionRequirements<'_>,
        services: ConsumerActionServiceView<'_>,
    ) -> CoreResult<ConsumerActionBounds> {
        if self.declarations.native_operation.load(Ordering::Relaxed) {
            return Err(invalid());
        }
        let mut bounds = self
            .inner
            .qualify_action(operation, requirements, services)?;
        bounds.exchange_bytes += self.declarations.native_bytes.load(Ordering::Relaxed);
        bounds.temporary_bytes += self.declarations.exchange_temporary.load(Ordering::Relaxed);
        Ok(bounds)
    }
    fn continuation_contract<'a>(
        &'a self,
        invoke: &'a ConsumerActionOperation,
    ) -> CoreResult<&'a dyn Any> {
        self.inner.continuation_contract(invoke)
    }
    fn qualify_continuation(
        &self,
        control: &ConsumerActionOperation,
        origin: &dyn Any,
    ) -> CoreResult<()> {
        self.inner.qualify_continuation(control, origin)
    }
    fn destination(
        &self,
        program: &dyn ConsumerActionProgram,
        continuation: Option<&dyn Any>,
    ) -> CoreResult<Box<str>> {
        self.inner.destination(program, continuation)
    }
    fn start(
        &self,
        program: &dyn ConsumerActionProgram,
        request: ConsumerActionRequest<'_>,
    ) -> CoreResult<Box<dyn ConsumerActionExchange>> {
        self.declarations.starts.fetch_add(1, Ordering::Relaxed);
        self.inner.start(program, request)
    }
}
fn prepare(
    text: &str,
    definition_bank: Arc<HostResourceAccounts>,
    declarations: &Arc<Declarations>,
    count: &Arc<AtomicUsize>,
) -> CoreResult<ConsumerActionDefinition> {
    let config = action_config();
    let writer = declarations.clone();
    let registry = ConsumerActionRegistry::try_new_revisioned(
        (0..3)
            .map(|i| {
                let declarations = declarations.clone();
                ConsumerActionRegistration::new(
                    CountedPreparation {
                        inner: HttpActionPreparation::new(config, BindingId::new(90 + i)),
                        count: count.clone(),
                        declarations: declarations.clone(),
                    },
                    move |requirements| {
                        if declarations
                            .static_capability_change
                            .swap(false, Ordering::Relaxed)
                        {
                            declarations
                                .preparation_work
                                .fetch_add(1, Ordering::Relaxed);
                            declarations
                                .selection_revision
                                .fetch_add(1, Ordering::Relaxed);
                        }
                        HttpActionPreparation::supports(requirements)
                    },
                )
            })
            .collect(),
        move || Some(writer.selection_revision.load(Ordering::Relaxed)),
    )?;
    let select = |id| ConsumerSelector {
        binding: Some(BindingId::new(id)),
        ..Default::default()
    };
    let thing: Thing = serde_json::from_str(text).unwrap();
    registry.prepare_action(
        &thing,
        "run",
        ConsumerActionSelectors {
            invoke: select(90),
            query: select(91),
            cancel: select(92),
        },
        &limits(),
        definition_bank,
        &mut budget(),
    )
}

fn executions(
    definition: &ConsumerActionDefinition,
    owners: [(&RetainedConsumerServices, &Arc<Declarations>); 3],
    binding_offset: u32,
) -> ConsumerActionExecutions {
    ConsumerActionExecutions::for_definition(definition, |operation| {
        let i = (operation.binding.get() - 90) as usize;
        let (services, declarations) = owners[i];
        let executor = Rc::new(DeclaredExecutor {
            inner: HttpActionConsumer::new(
                action_config(),
                BindingId::new(operation.binding.get() + binding_offset),
                BindingGeneration::INITIAL,
                i as u32,
            ),
            declarations: declarations.clone(),
        });
        ConsumerActionExecution::new(executor, services)
    })
}
fn associate(
    owner: &ConsumerInstance,
    definition: &Rc<ConsumerActionDefinition>,
    actual: ConsumerActionExecutions,
    bank: Arc<HostResourceAccounts>,
) -> ConsumerActionAssociation {
    let installed = ConsumerActionInstallation::try_new(definition.clone(), actual, &bank)
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    ConsumerActionAssociation::try_new(owner.reference(), installed, bank)
        .unwrap_or_else(|e| panic!("{:?}", e.error()))
}
fn live(b: &HostResourceAccounts) -> u64 {
    b.account(ResourceKind::EngineLiveBytesGlobalMax).used()
}

#[test]
fn physical_services_are_funded_once_across_operations_and_installations() {
    let measure = |bytes| {
        let services_bank = bank();
        let installation_bank = bank();
        let definition_banks = [bank(), bank()];
        let declarations = Arc::new(Declarations::default());
        let count = Arc::new(AtomicUsize::new(0));
        let text = td("127.0.0.1:9".parse().unwrap(), None);
        let definitions = definition_banks
            .each_ref()
            .map(|bank| Rc::new(prepare(&text, bank.clone(), &declarations, &count).unwrap()));
        assert_eq!(count.load(Ordering::Relaxed), 6);
        let definition_charge = live(&definition_banks[0]);
        let services = retained(
            &services_bank,
            &declarations,
            bytes,
            Arc::new(Policy::default()),
        );
        let physical = live(&services_bank);
        let installations = definitions.each_ref().map(|definition| {
            let actual = executions(definition, [(&services, &declarations); 3], 0);
            ConsumerActionInstallation::try_new(definition.clone(), actual, &installation_bank)
                .ok()
                .unwrap()
        });
        assert_eq!(live(&services_bank), physical);
        drop((definitions, services));
        assert_eq!(live(&services_bank), physical);
        drop(installations);
        assert_eq!(declarations.drops.load(Ordering::Relaxed), 2);
        for bank in &definition_banks {
            clean(bank);
        }
        clean(&services_bank);
        clean(&installation_bank);
        (physical, definition_charge)
    };
    let small = measure((32, 32));
    for bytes in [(60032, 32), (32, 60032)] {
        let large = measure(bytes);
        assert_eq!(large.0 - small.0, 60000);
        assert_eq!(large.1, small.1);
    }
}

#[test]
fn installed_declarations_refuse_changed_work_without_refresh() {
    for case in 0..10 {
        let sb = bank();
        let db = bank();
        let ab = bank();
        let eb = bank();
        let declarations = Arc::new(Declarations::default());
        let count = Arc::new(AtomicUsize::new(0));
        let definition = Rc::new(
            prepare(
                &td("127.0.0.1:9".parse().unwrap(), None),
                db.clone(),
                &declarations,
                &count,
            )
            .unwrap(),
        );
        let services = retained(&sb, &declarations, (32, 32), Arc::new(Policy::default()));
        let owner = instance();
        let actual = || executions(&definition, [(&services, &declarations); 3], 0);
        let original = ConsumerActionInstallation::try_new(definition.clone(), actual(), &ab)
            .ok()
            .unwrap();
        let association =
            ConsumerActionAssociation::try_new(owner.reference(), original.clone(), ab.clone())
                .ok()
                .unwrap();
        match case {
            0 => declarations.data_bytes.store(123456, Ordering::Relaxed),
            1 => declarations.data_temporary.store(1, Ordering::Relaxed),
            2 => declarations.body_limit.store(2, Ordering::Relaxed),
            3 => declarations.media.store(true, Ordering::Relaxed),
            4 => declarations.unsupported.store(true, Ordering::Relaxed),
            5 => declarations.native_bytes.store(123456, Ordering::Relaxed),
            6 => declarations.exchange_temporary.store(1, Ordering::Relaxed),
            7 => declarations.native_identity.store(true, Ordering::Relaxed),
            8 => declarations.native_operation.store(true, Ordering::Relaxed),
            _ => declarations.access_bytes.store(123456, Ordering::Relaxed),
        }
        let before = live(&ab);
        let refusal = ConsumerActionAssociation::try_new(owner.reference(), original, ab.clone())
            .err()
            .expect("old installation keeps its original qualification");
        assert!(Rc::ptr_eq(refusal.into_parts().0.definition(), &definition));
        let fresh = ConsumerActionInstallation::try_new(definition.clone(), actual(), &ab);
        if matches!(case, 0 | 3 | 4 | 8 | 9) {
            let ((returned, offered), _) = fresh.err().unwrap().into_parts();
            assert!(Rc::ptr_eq(&returned, &definition));
            assert!(Arc::ptr_eq(&offered.invoke.access, &services.access));
        } else {
            assert!(fresh.is_ok());
            drop(fresh);
        }
        assert_eq!(live(&ab), before);
        let capacity = ConsumerActions::try_new(1, eb.clone()).unwrap();
        let input = payload(b"12").unwrap();
        let original = input.body.clone();
        let refusal = capacity
            .invoke_action(&association, Some(input), Deadline::NONE, now())
            .err()
            .expect("old association keeps its original qualification");
        assert!(Arc::ptr_eq(
            &original,
            &refusal.into_parts().0.unwrap().body
        ));
        assert!(capacity.is_idle());
        assert_eq!(declarations.starts.load(Ordering::Relaxed), 0);
        drop((capacity, association, definition, services, owner));
        for bank in [&sb, &db, &ab, &eb] {
            clean(bank);
        }
    }
}

#[test]
fn preparation_fences_static_capability_and_compiler_changes() {
    for during_static_check in [false, true] {
        let db = bank();
        let declarations = Arc::new(Declarations::default());
        let count = Arc::new(AtomicUsize::new(0));
        if during_static_check {
            declarations
                .static_capability_change
                .store(true, Ordering::Relaxed);
        } else {
            declarations.compile_change.store(true, Ordering::Relaxed);
        }
        assert!(
            prepare(
                &td("127.0.0.1:9".parse().unwrap(), None),
                db.clone(),
                &declarations,
                &count
            )
            .is_err()
        );
        assert_eq!(
            count.load(Ordering::Relaxed),
            if during_static_check { 0 } else { 3 }
        );
        clean(&db);
    }
}

#[test]
fn real_http_definition_serves_independent_associations_and_execution_capacity() {
    io().block_on(async {
        let mut producer = Producer::new();
        let sb = bank();
        let db = bank();
        let ab = [bank(), bank(), bank()];
        let eb = [bank(), bank()];
        let declarations = Arc::new(Declarations::default());
        let count = Arc::new(AtomicUsize::new(0));
        let definition = Rc::new(
            prepare(
                &td(producer.address, None),
                db.clone(),
                &declarations,
                &count,
            )
            .unwrap(),
        );
        assert_eq!(live(&sb), 0);
        let definition_charge = live(&db);
        let policy_a = Arc::new(Policy::default());
        let services = retained(&sb, &declarations, (60032, 60032), policy_a.clone());
        let service_charge = live(&sb);
        let owners = [instance(), instance(), instance()];
        let policy_b = Arc::new(Policy::default());
        let independent_declarations = Arc::new(Declarations::default());
        let independent = retained(
            &ab[1],
            &independent_declarations,
            (32, 32),
            policy_b.clone(),
        );
        let a = associate(
            &owners[0],
            &definition,
            executions(&definition, [(&services, &declarations); 3], 0),
            ab[0].clone(),
        );
        let b = associate(
            &owners[1],
            &definition,
            executions(
                &definition,
                [(&independent, &independent_declarations); 3],
                100,
            ),
            ab[1].clone(),
        );
        let c = associate(
            &owners[2],
            &definition,
            executions(
                &definition,
                [(&independent, &independent_declarations); 3],
                200,
            ),
            ab[2].clone(),
        );
        assert!(Rc::ptr_eq(a.definition(), b.definition()));
        assert_eq!(count.load(Ordering::Relaxed), 3);
        assert_eq!((live(&sb), live(&db)), (service_charge, definition_charge));
        assert!(
            ab.iter()
                .all(|b| b.account(ResourceKind::PendingHandlerCallsGlobalMax).used() == 0)
        );
        let capacities = [
            ConsumerActions::try_new(1, eb[0].clone()).unwrap(),
            ConsumerActions::try_new(1, eb[1].clone()).unwrap(),
        ];
        let first = capacities[0]
            .invoke_action(&a, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        let first_identity = first.identity().unwrap();
        producer.drive(&first, ConsumerActionState::Pending).await;
        let p = payload(b"12").unwrap();
        let original = p.body.clone();
        let refusal = capacities[0]
            .invoke_action(&b, Some(p), Deadline::NONE, now())
            .err()
            .unwrap();
        let (p, _) = refusal.into_parts();
        assert!(Arc::ptr_eq(&original, &p.unwrap().body));
        let second = capacities[1]
            .invoke_action(&b, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer.drive(&second, ConsumerActionState::Pending).await;
        let second_identity = second.identity().unwrap();
        assert_ne!(first_identity, second_identity);
        assert_eq!(first_identity.consumer(), &owners[0].reference());
        assert_eq!(second_identity.consumer(), &owners[1].reference());
        drop(b); // A view never revokes the admitted work.
        owners[0].revoke();
        producer.drive(&first, ConsumerActionState::Closed).await;
        second.request_cancel(now()).unwrap();
        producer.drive(&second, ConsumerActionState::Pending).await;
        assert_eq!(
            second.remote_cancellation().unwrap(),
            ConsumerActionCancellation::Requested
        );
        producer.counts.complete.set(true);
        second.query(now()).unwrap();
        producer
            .drive(&second, ConsumerActionState::Completed)
            .await;
        let first_result = first.take_settlement(now()).unwrap();
        let second_result = second.take_settlement(now()).unwrap();
        assert!(first_result.result().is_err());
        assert_eq!(second_result.result().unwrap().data().unwrap().body, b"24");
        assert_eq!(second_result.identity(), &second_identity);
        assert_eq!(
            second_result.selected_form(Operation::QueryAction).unwrap(),
            (
                HttpActionConsumer::new(
                    action_config(),
                    BindingId::new(191),
                    BindingGeneration::INITIAL,
                    1
                )
                .identity(),
                1
            )
        );
        assert_eq!(
            second_result
                .selected_form(Operation::CancelAction)
                .unwrap(),
            (
                HttpActionConsumer::new(
                    action_config(),
                    BindingId::new(192),
                    BindingGeneration::INITIAL,
                    2
                )
                .identity(),
                2
            )
        );
        assert!(
            policy_b
                .log
                .lock()
                .unwrap()
                .iter()
                .any(|(_, op, target)| *op == Operation::CancelAction
                    && target.contains("/stop?id="))
        );
        // Settlement frees a slot, while a distinct retained quota stays with the result.
        let third = capacities[1]
            .invoke_action(&c, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer.drive(&third, ConsumerActionState::Pending).await;
        third.query(now()).unwrap();
        producer.drive(&third, ConsumerActionState::Completed).await;
        let third_result = third.take_settlement(now()).unwrap();
        assert!(third_result.result().is_ok());
        let output = independent_declarations.last_output.load(Ordering::Relaxed);
        let third_result = Rc::new(third_result);
        let shared_result = third_result.clone();
        assert_eq!(
            shared_result
                .result()
                .unwrap()
                .data()
                .unwrap()
                .body
                .as_ptr() as usize,
            output
        );
        assert_eq!(count.load(Ordering::Relaxed), 3);
        assert_eq!(producer.counts.invoked.get(), 3);
        drop((
            first,
            second,
            third,
            capacities,
            a,
            c,
            definition,
            services,
            independent,
            owners,
        ));
        assert!(live(&sb) > 0 && live(&db) > 0);
        assert!(
            ab.iter()
                .all(|b| b.account(ResourceKind::PendingHandlerCallsGlobalMax).used() == 1)
        );
        drop((first_result, second_result, third_result));
        assert_eq!(
            shared_result
                .result()
                .unwrap()
                .data()
                .unwrap()
                .body
                .as_ptr() as usize,
            output
        );
        assert_eq!(shared_result.result().unwrap().data().unwrap().body, b"24");
        assert_eq!(live(&sb), 0);
        assert!(live(&db) > 0);
        drop((shared_result, first_identity, second_identity));
        assert_eq!(declarations.drops.load(Ordering::Relaxed), 2);
        for b in [&sb, &db, &ab[0], &ab[1], &ab[2], &eb[0], &eb[1]] {
            clean(b);
        }
        producer.finish();
    });
}

#[test]
fn real_http_observed_dependency_change_is_irreversible_and_retains_native_output() {
    io().block_on(async {
        for case in 0..7 {
            let mut producer = Producer::new();
            let sb = bank();
            let db = bank();
            let ab = bank();
            let eb = bank();
            let declarations = [0, 1, 2].map(|_| Arc::new(Declarations::default()));
            let services = [0, 1, 2]
                .map(|i| retained(&sb, &declarations[i], (32, 32), Arc::new(Policy::default())));
            let definition = Rc::new(
                prepare(
                    &td(producer.address, None),
                    db.clone(),
                    &declarations[0],
                    &Arc::new(AtomicUsize::new(0)),
                )
                .unwrap(),
            );
            let owner = instance();
            let association = associate(
                &owner,
                &definition,
                executions(
                    &definition,
                    [0, 1, 2].map(|i| (&services[i], &declarations[i])),
                    0,
                ),
                ab.clone(),
            );
            let calls = ConsumerActions::try_new(1, eb.clone()).unwrap();
            let h = calls
                .invoke_action(&association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap();
            let identity = h.identity().unwrap();
            producer.drive(&h, ConsumerActionState::Pending).await;
            producer.counts.complete.set(true);
            h.query(now()).unwrap();
            if case == 0 {
                declarations[1]
                    .validation_change
                    .store(true, Ordering::Relaxed);
            } else {
                producer.drive(&h, ConsumerActionState::Completed).await;
                match case {
                    1 => declarations[1].revision.store(1, Ordering::Relaxed),
                    2 => declarations[1].native_bytes.store(1, Ordering::Relaxed),
                    3 => declarations[1].data_revision.store(1, Ordering::Relaxed),
                    4 => declarations[1].access_backing.store(1, Ordering::Relaxed),
                    5 => declarations[0].revision.store(1, Ordering::Relaxed),
                    _ => declarations[0].native_bytes.store(1, Ordering::Relaxed),
                }
            }
            producer.drive(&h, ConsumerActionState::Closed).await;
            declarations[1].revision.store(0, Ordering::Relaxed);
            declarations[1].data_revision.store(0, Ordering::Relaxed);
            declarations[1].native_bytes.store(0, Ordering::Relaxed);
            declarations[1].access_backing.store(0, Ordering::Relaxed);
            declarations[0].revision.store(0, Ordering::Relaxed);
            declarations[0].native_bytes.store(0, Ordering::Relaxed);
            assert!(h.query(now()).is_err());
            let s = h.take_settlement(now()).unwrap();
            assert_eq!(s.identity(), &identity);
            assert!(s.result().is_err());
            assert_eq!(
                s.native_result()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .data()
                    .unwrap()
                    .body,
                b"24"
            );
            drop((h, calls, association, definition, services, owner));
            assert!(live(&sb) > 0 && live(&db) > 0);
            drop((s, identity));
            for b in [&sb, &db, &ab, &eb] {
                clean(b);
            }
            producer.finish();
        }
    });
}

#[test]
fn real_http_association_quota_spans_independent_capacities_and_retained_settlements() {
    io().block_on(async {
        let mut producer = Producer::new();
        let sb = bank();
        let db = bank();
        let mut quota_limits = limits();
        assert!(quota_limits.set(ResourceKind::PendingHandlerCallsGlobalMax, Some(1)));
        let ab = Arc::new(HostResourceAccounts::new(&quota_limits));
        let eb = [bank(), bank()];
        let declarations = Arc::new(Declarations::default());
        let services = retained(&sb, &declarations, (32, 32), Arc::new(Policy::default()));
        let definition = Rc::new(
            prepare(
                &td(producer.address, None),
                db.clone(),
                &declarations,
                &Arc::new(AtomicUsize::new(0)),
            )
            .unwrap(),
        );
        let owner = instance();
        let association = associate(
            &owner,
            &definition,
            executions(&definition, [(&services, &declarations); 3], 0),
            ab.clone(),
        );
        let capacities = [
            ConsumerActions::try_new(1, eb[0].clone()).unwrap(),
            ConsumerActions::try_new(1, eb[1].clone()).unwrap(),
        ];
        let first = capacities[0]
            .invoke_action(&association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer.drive(&first, ConsumerActionState::Pending).await;
        let refuse = || {
            let before = live(&eb[1]);
            let p = payload(b"12").unwrap();
            let original = p.body.clone();
            let refusal = capacities[1]
                .invoke_action(&association, Some(p), Deadline::NONE, now())
                .err()
                .unwrap();
            let (p, _) = refusal.into_parts();
            assert!(Arc::ptr_eq(&original, &p.unwrap().body));
            assert!(capacities[1].is_idle());
            assert_eq!(live(&eb[1]), before);
        };
        refuse();
        producer.counts.complete.set(true);
        first.query(now()).unwrap();
        producer.drive(&first, ConsumerActionState::Completed).await;
        let settlement = first.take_settlement(now()).unwrap();
        assert!(capacities[0].is_idle());
        refuse(); // A free slot cannot refund retained result quota.
        assert_eq!(producer.counts.invoked.get(), 1);
        drop(settlement);
        let second = capacities[1]
            .invoke_action(&association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer.drive(&second, ConsumerActionState::Pending).await;
        assert!(first.identity().is_err()); // Stale handle cannot address the new capacity.
        second.query(now()).unwrap();
        producer
            .drive(&second, ConsumerActionState::Completed)
            .await;
        let settlement = second.take_settlement(now()).unwrap();
        assert!(settlement.result().is_ok());
        assert_eq!(producer.counts.invoked.get(), 2);
        drop((
            first,
            second,
            capacities,
            association,
            definition,
            services,
            owner,
            settlement,
        ));
        for b in [&sb, &db, &ab, &eb[0], &eb[1]] {
            clean(b);
        }
        producer.finish();
    });
}

#[test]
fn real_http_unused_cancel_dependency_cannot_revoke_original_work_or_query_result() {
    io().block_on(async {
        for retired_cancel in [false, true] {
            for case in 0..6 {
                let mut producer = Producer::new();
                let sb = bank();
                let db = bank();
                let ab = bank();
                let eb = bank();
                let declarations = [0, 1, 2].map(|_| Arc::new(Declarations::default()));
                let policies = [0, 1, 2].map(|_| Arc::new(Policy::default()));
                let services = [0, 1, 2]
                    .map(|i| retained(&sb, &declarations[i], (32, 32), policies[i].clone()));
                let definition = Rc::new(
                    prepare(
                        &td(producer.address, None),
                        db.clone(),
                        &declarations[0],
                        &Arc::new(AtomicUsize::new(0)),
                    )
                    .unwrap(),
                );
                let owner = instance();
                let actual = || {
                    executions(
                        &definition,
                        [0, 1, 2].map(|i| (&services[i], &declarations[i])),
                        0,
                    )
                };
                let association = associate(&owner, &definition, actual(), ab.clone());
                let calls = ConsumerActions::try_new(2, eb.clone()).unwrap();
                let h = calls
                    .invoke_action(&association, payload(b"12"), Deadline::NONE, now())
                    .ok()
                    .unwrap();
                let identity = h.identity().unwrap();
                producer.drive(&h, ConsumerActionState::Pending).await;
                if retired_cancel {
                    h.request_cancel(now()).unwrap();
                    producer.drive(&h, ConsumerActionState::Pending).await;
                }
                let cancellation = h.remote_cancellation().unwrap();
                match case {
                    0 => declarations[2].revision.store(1, Ordering::Relaxed),
                    1 => declarations[2].access_backing.store(1, Ordering::Relaxed),
                    2 => declarations[2]
                        .access_bytes
                        .store(123456, Ordering::Relaxed),
                    3 => declarations[2].native_bytes.store(1, Ordering::Relaxed),
                    4 => declarations[2]
                        .exchange_temporary
                        .store(1, Ordering::Relaxed),
                    _ => policies[2].denied.store(true, Ordering::Relaxed),
                }
                assert_eq!(
                    h.progress(&mut cx(), now()).unwrap(),
                    ActionTurn::Idle,
                    "retired={retired_cancel}, case={case}"
                );
                assert!(h.first_cause().unwrap().is_none());
                if case != 5 {
                    let rebound =
                        ConsumerActionInstallation::try_new(definition.clone(), actual(), &ab);
                    assert_eq!(rebound.is_ok(), matches!(case, 0 | 3 | 4));
                    drop(rebound);
                    let p = payload(b"12").unwrap();
                    let original = p.body.clone();
                    let refusal = calls
                        .invoke_action(&association, Some(p), Deadline::NONE, now())
                        .err()
                        .unwrap();
                    let (p, _) = refusal.into_parts();
                    assert!(Arc::ptr_eq(&original, &p.unwrap().body));
                }
                assert!(h.request_cancel(now()).is_err());
                assert_eq!(h.state().unwrap(), ConsumerActionState::Pending);
                assert!(h.first_cause().unwrap().is_none());
                assert_eq!(h.remote_cancellation().unwrap(), cancellation);
                assert_eq!(
                    declarations[2].starts.load(Ordering::Relaxed),
                    usize::from(retired_cancel)
                );
                producer.counts.complete.set(true);
                h.query(now()).unwrap();
                producer.drive(&h, ConsumerActionState::Completed).await;
                let result = h.take_settlement(now()).unwrap();
                assert_eq!(result.identity(), &identity);
                assert_eq!(result.result().unwrap().data().unwrap().body, b"24");
                assert_eq!(result.remote_cancellation(), cancellation);
                assert_eq!(producer.counts.invoked.get(), 1);
                assert_eq!(producer.counts.cancelled.get(), usize::from(retired_cancel));
                assert!(
                    policies[0]
                        .log
                        .lock()
                        .unwrap()
                        .iter()
                        .all(|(_, op, _)| *op == Operation::InvokeAction)
                );
                assert!(
                    policies[1]
                        .log
                        .lock()
                        .unwrap()
                        .iter()
                        .all(|(_, op, target)| *op == Operation::QueryAction
                            && target.contains("/status?id="))
                );
                drop((h, calls, association, definition, services, owner));
                assert!(live(&sb) > 0 && live(&db) > 0);
                drop((result, identity));
                for b in [&sb, &db, &ab, &eb] {
                    clean(b);
                }
                producer.finish();
            }
        }
    });
}

#[test]
fn real_http_query_output_uses_its_own_body_allowance_and_validator() {
    io().block_on(async {
        for (invoke_limit, query_limit, query_valid) in [(2, 8, true), (32, 1, false)] {
            let mut producer = Producer::new();
            let sb = bank();
            let db = bank();
            let ab = bank();
            let eb = bank();
            let declarations = [0, 1, 2].map(|_| Arc::new(Declarations::default()));
            declarations[0]
                .body_limit
                .store(invoke_limit, Ordering::Relaxed);
            declarations[1]
                .body_limit
                .store(query_limit, Ordering::Relaxed);
            let services = [0, 1, 2]
                .map(|i| retained(&sb, &declarations[i], (32, 32), Arc::new(Policy::default())));
            let definition = Rc::new(
                prepare(
                    &td(producer.address, None),
                    db.clone(),
                    &declarations[0],
                    &Arc::new(AtomicUsize::new(0)),
                )
                .unwrap(),
            );
            let owner = instance();
            let association = associate(
                &owner,
                &definition,
                executions(
                    &definition,
                    [0, 1, 2].map(|i| (&services[i], &declarations[i])),
                    0,
                ),
                ab.clone(),
            );
            let calls = ConsumerActions::try_new(1, eb.clone()).unwrap();
            let h = calls
                .invoke_action(&association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap();
            let identity = h.identity().unwrap();
            producer.drive(&h, ConsumerActionState::Pending).await;
            *producer.counts.output.borrow_mut() = Some(if query_valid {
                b"2400".to_vec()
            } else {
                b"24".to_vec()
            });
            producer.counts.complete.set(true);
            h.query(now()).unwrap();
            let expected = if query_valid {
                ConsumerActionState::Completed
            } else {
                ConsumerActionState::Closed
            };
            let end = Instant::now() + Duration::from_secs(5);
            loop {
                h.progress(&mut cx(), now()).unwrap();
                let state = h.state().unwrap();
                if matches!(
                    state,
                    ConsumerActionState::Completed | ConsumerActionState::Closed
                ) {
                    assert_eq!(
                        state, expected,
                        "Invoke limit {invoke_limit}, Query limit {query_limit}"
                    );
                    break;
                }
                producer.step();
                assert!(Instant::now() < end);
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            let s = h.take_settlement(now()).unwrap();
            assert_eq!(s.identity(), &identity);
            assert_eq!(s.result().is_ok(), query_valid);
            assert!(s.native_result().unwrap().is_ok());
            assert_eq!(
                declarations[0].validations.load(Ordering::Relaxed),
                1,
                "Invoke validates only its input"
            );
            assert_eq!(
                declarations[1].validations.load(Ordering::Relaxed),
                usize::from(query_valid)
            );
            drop((h, calls, association, definition, services, owner));
            assert!(live(&sb) > 0 && live(&db) > 0);
            drop((s, identity));
            for b in [&sb, &db, &ab, &eb] {
                clean(b);
            }
            producer.finish();
        }
    });
}
