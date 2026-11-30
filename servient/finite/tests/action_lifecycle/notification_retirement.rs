use super::*;
use clinkz_wot_core::{
    BindingInputRejection, BindingOperationalError, Deadline,
    host_accounts::HostResourceAccounts,
    notification::NotificationKind,
    publication::{
        ClosedProducerParticipation, NativeNotificationPublication, NativePublicationOutcome,
        NotificationRoute, ProducerNotificationBinding, ProducerNotificationServices,
        ProducerOwnerToken, ProducerParticipationId, PublicationData, PublicationEffect,
    },
};
use clinkz_wot_foundation::{
    ClockId, GatewayDefaultV1, MonotonicInstant, ResourceKind, StaticResourceProfile,
};
use clinkz_wot_servient_finite::{
    CapturedNotificationRoute, CapturedProducerRoutes, ProducerNotificationSource,
};
use std::{
    any::Any,
    task::{Context, Waker},
};

struct NotificationMember {
    instance: ProducerInstanceKey,
    owner: ProducerOwnerToken,
    id: ProducerParticipationId,
    gate: Rc<ProducerIngressGate>,
    target: AffordanceTarget,
    route: NotificationRoute,
    ready: bool,
    funding: Option<Rc<dyn Any>>,
}
impl ClosedProducerParticipation for NotificationMember {
    fn observe_installation(&self, _: &mut PublicationObserver<'_>) -> CoreResult<()> {
        Ok(())
    }
    fn associated_with(&self, owner: &ProducerOwnerToken, key: ProducerInstanceKey) -> bool {
        self.instance == key && self.owner.same_owner(owner)
    }
    fn participation_id(&self) -> &ProducerParticipationId {
        &self.id
    }
    fn retain_owner(&mut self, owner: Rc<dyn Any>) {
        assert!(self.funding.replace(owner).is_none());
    }
    fn begin_retire(&mut self, _: ProducerRetirement) {
        self.gate.withdraw();
        self.ready = false;
    }
    fn ready_for(&self, owner: &ProducerOwnerToken, key: ProducerInstanceKey) -> bool {
        self.ready && self.gate.is_staged() && self.associated_with(owner, key)
    }
    fn ingress_gate(&self) -> &Rc<ProducerIngressGate> {
        &self.gate
    }
    fn retired(&self) -> bool {
        !self.ready && self.gate.is_withdrawn()
    }
}
impl ProducerNotificationBinding for NotificationMember {
    type Publication = Emission;

    fn producer_instance(&self) -> ProducerInstanceKey {
        self.instance
    }
    fn poll_participation(
        &mut self,
        _: &mut Context<'_>,
        _: &mut WorkBudget,
    ) -> Poll<CoreResult<()>> {
        self.ready = !self.gate.is_withdrawn();
        Poll::Ready(Ok(()))
    }
    fn notification_route(
        &self,
        target: &AffordanceTarget,
        kind: NotificationKind,
    ) -> Option<&NotificationRoute> {
        (target == &self.target && kind == NotificationKind::Event).then_some(&self.route)
    }
    fn start_publication(
        &mut self,
        route: &NotificationRoute,
        data: PublicationData,
    ) -> Result<Emission, BindingInputRejection<PublicationData>> {
        if self.gate.is_open() && self.route.same_mapping(route) {
            return Ok(Emission(Some(data)));
        }
        Err(BindingInputRejection::new(
            data,
            BindingOperationalError::new(CoreError::StaleHandle(ErrorContext::new(
                ErrorPhase::Delivery,
                RetryClass::Never,
            ))),
        ))
    }
}

struct Emission(Option<PublicationData>);
impl NativeNotificationPublication for Emission {
    fn poll_publish(
        &mut self,
        _: &mut Context<'_>,
        _: &mut WorkBudget,
        cancel: bool,
    ) -> Poll<NativePublicationOutcome> {
        assert_eq!(self.0.as_ref().unwrap().payload().body.as_ref(), b"7");
        Poll::Ready(NativePublicationOutcome {
            effect: if cancel {
                PublicationEffect::NotPublished
            } else {
                PublicationEffect::LocallyPublished
            },
            cause: None,
        })
    }
    fn poll_retire(&mut self, _: &mut Context<'_>, _: &mut WorkBudget) -> Poll<CoreResult<()>> {
        self.0.take();
        Poll::Ready(Ok(()))
    }
}

struct EventServices;
impl ProducerNotificationServices for EventServices {
    fn authorize(&self, _: &PublicationData, _: &mut WorkBudget) -> CoreResult<()> {
        Ok(())
    }
    fn validate(&self, data: &PublicationData, _: &mut WorkBudget) -> CoreResult<()> {
        if data.kind() == NotificationKind::Event && data.payload().body.as_ref() == b"7" {
            Ok(())
        } else {
            Err(CoreError::Validation(ErrorContext::new(
                ErrorPhase::Validate,
                RetryClass::Never,
            )))
        }
    }
}

#[test]
fn orphaned_notification_retirement_spends_no_cleanup_credit_on_live_sibling_actions() {
    const ROUTES: usize = 32;
    const ACTIONS: usize = 128;
    let authority = key(1);
    let sibling = authority.key();
    let trace = Rc::new(RefCell::new(Trace::default()));
    let ready = Rc::new(Cell::new(false));
    let action_owner = instance(
        authority,
        trace.clone(),
        ready.clone(),
        false,
        false,
        false,
        Rc::default(),
    );
    let mut owner = RawProducerServient::try_new(
        vec![action_owner],
        RawProducerRegistryLimits {
            instances: 2,
            behaviors_per_instance: ROUTES,
            target_name_bytes: 64,
        },
    )
    .ok()
    .unwrap();
    owner
        .enable_raw_actions(RawActionLimits {
            invocations: ACTIONS,
            application_work_bytes: 64 * ACTIONS,
            ..limits()
        })
        .unwrap();
    let target = AffordanceTarget::Action("run".into());
    let input = caller("alice");
    let handles: Vec<_> = (0..ACTIONS)
        .map(|_| {
            owner
                .invoke_raw_action(request(sibling, &target, &input), &mut work_budget())
                .unwrap()
        })
        .collect();
    assert_eq!(trace.borrow().started, ACTIONS);

    let authority = key(2);
    let orphan = authority.key();
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let funded = [
        ResourceKind::BindingRoutesGlobalMax,
        ResourceKind::RouteReadinessTokensGlobalMax,
    ];
    let funding = Rc::new(funded.map(|kind| bank.reserve(kind, ROUTES as u64).unwrap()));
    let mut members = Vec::new();
    let mut sources = Vec::new();
    let mut routes = Vec::new();
    let services = Rc::new(EventServices);
    for index in 0..ROUTES {
        let source = ProducerNotificationSource::event(format!("event{index}"));
        let route = NotificationRoute::new((BindingId::new(10), BindingGeneration::INITIAL));
        routes.push(CapturedNotificationRoute {
            target: source.target(),
            kind: source.kind(),
            route: route.clone(),
            services: services.clone(),
            data_bytes: 256,
        });
        let mut member = NotificationMember {
            instance: orphan,
            owner: owner.participation_token(),
            id: ProducerParticipationId::new(),
            gate: Rc::default(),
            target: source.target(),
            route,
            ready: false,
            funding: None,
        };
        member.retain_owner(funding.clone());
        members.push(member);
        sources.push(source);
    }
    // This raw caller provisions the captured routes and backing directly.
    let instance = RawProducerInstance::new(authority, vec![])
        .with_notification_sources(sources, &mut work_budget())
        .ok()
        .unwrap()
        .with_description(Arc::from(r#"{"title":"Notification retirement fixture"}"#));
    let mut lifetime = WorkBudget::new().with_remaining(WorkClass::CleanupItems, ROUTES as u64);
    let mut publication = owner
        .prepare_composed_publication(
            instance,
            None,
            &members
                .iter()
                .map(|member| member as &dyn ClosedProducerParticipation)
                .collect::<Vec<_>>(),
            CapturedProducerRoutes {
                actions: vec![],
                notifications: routes,
            },
            &mut lifetime,
        )
        .ok()
        .unwrap();
    assert_eq!(lifetime.remaining(WorkClass::CleanupItems), 0);
    publication.retain_owner(funding).unwrap();

    let mut cx = Context::from_waker(Waker::noop());
    for member in &mut members {
        assert!(
            owner
                .step_notifications(member, &mut cx, &mut work_budget())
                .unwrap()
                .is_ready()
        );
    }
    owner
        .publish_composed(
            &mut publication,
            &mut members
                .iter_mut()
                .map(|member| member as &mut dyn ClosedProducerParticipation)
                .collect::<Vec<_>>(),
        )
        .unwrap();
    assert!(owner.description(orphan).is_some());
    let event = members[0].target.clone();
    let now = MonotonicInstant::new(ClockId::new(1), 0);
    let mut emission = owner
        .publish_notification(
            &mut members[0],
            orphan,
            event.clone(),
            PublicationData::EventData(Payload::new(b"7".as_slice(), "application/json")),
            Deadline::NONE,
            now,
            &mut work_budget(),
        )
        .ok()
        .unwrap();
    assert!(emission.step(&mut cx, &mut work_budget(), now).is_ready());

    drop(publication);
    assert!(owner.description(orphan).is_none());
    assert!(members.iter().all(|member| member.gate.is_withdrawn()));
    assert!(matches!(
        owner.retire_revoked_publication(orphan, &mut work_budget()),
        Err(CoreError::Backpressure(_))
    ));
    drop(members);
    assert!(matches!(
        owner.retire_revoked_publication(orphan, &mut work_budget()),
        Err(CoreError::Backpressure(_))
    ));
    assert_eq!(
        funded.map(|kind| bank.account(kind).used()),
        [ROUTES as u64; 2]
    );
    let result = emission.acknowledge().ok().unwrap();
    assert_eq!(
        (result.instance, result.target, result.native.effect),
        (orphan, event, PublicationEffect::LocallyPublished)
    );

    // Two registry entries, 32 original members, 32 route rows and one removal.
    let mut turn = WorkBudget::new().with_remaining(WorkClass::CleanupItems, 67);
    owner.retire_revoked_publication(orphan, &mut turn).unwrap();
    assert_eq!(turn.remaining(WorkClass::CleanupItems), 0);
    for kind in ResourceKind::ALL {
        assert_eq!(bank.account(kind).used(), 0, "{kind:?}");
    }
    assert_eq!(trace.borrow().cancels, 0);
    assert_eq!(trace.borrow().polls, 0);
    ready.set(true);
    for handle in handles {
        assert!(
            owner
                .step_raw_action(&handle, &mut work_budget())
                .unwrap()
                .is_ready()
        );
        let result = owner.take_raw_action_settlement(&handle).unwrap().unwrap();
        assert_eq!(result.instance, sibling);
        assert!(result.result().is_ok());
    }
    assert_eq!(trace.borrow().polls, ACTIONS);
    assert_eq!(trace.borrow().cancels, 0);
}
