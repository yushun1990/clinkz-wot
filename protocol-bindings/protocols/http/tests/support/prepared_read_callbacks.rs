use super::*;

#[test]
fn original_revisions_and_bounds_fence_admission_progress_and_unread_handoff() {
    for dependency in ["data", "native", "access", "bounds"] {
        for edge in [
            Edge::Resolve,
            Edge::Access,
            Edge::Issue,
            Edge::Poll,
            Edge::Validate,
        ] {
            let h = harness(1, None);
            let probe = h.probe.clone();
            hook(edge, move || match dependency {
                "data" => {
                    probe.data_revision.fetch_add(1, Ordering::AcqRel);
                }
                "native" => {
                    probe.native_revision.fetch_add(1, Ordering::AcqRel);
                }
                "access" => {
                    probe.access_revision.fetch_add(1, Ordering::AcqRel);
                }
                "bounds" => probe.changed_bounds.store(true, Ordering::Release),
                _ => unreachable!(),
            });
            match read(&h.rt) {
                Err(_) => assert_eq!(h.probe.starts.load(Ordering::Relaxed), 0),
                Ok(mut call) => {
                    let result = settle(&mut call);
                    assert!(result.result().is_err(), "{dependency}");
                    drop((result, call));
                }
            }
            // A new call still checks the definition's original qualification.
            assert!(read(&h.rt).is_err());
            dispose(h);
        }
    }
}

#[test]
fn unread_result_rechecks_original_qualification_after_policy_callback() {
    for dependency in ["data", "native", "access"] {
        let h = harness(1, None);
        let mut call = read(&h.rt).unwrap();
        h.rt.1.step(&mut cx(), now()).unwrap();
        assert_eq!(h.probe.validations.load(Ordering::Relaxed), 1);
        let probe = h.probe.clone();
        hook(Edge::Access, move || {
            let revision = match dependency {
                "data" => &probe.data_revision,
                "native" => &probe.native_revision,
                "access" => &probe.access_revision,
                _ => unreachable!(),
            };
            revision.fetch_add(1, Ordering::AcqRel);
        });
        let result = settle(&mut call);
        assert!(result.result().is_err());
        assert!(matches!(
            result.native_outcome(),
            ConsumerNativeOutcome::Returned(Ok(_))
        ));
        drop((result, call));
        dispose(h);
    }
}
