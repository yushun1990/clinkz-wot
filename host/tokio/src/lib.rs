//! Ownership of an application-supplied, independently driven Tokio facility.
use std::sync::Arc;
use tokio::runtime::{Handle, Runtime, RuntimeFlavor};

/// Retains the actual multi-thread runtime. Bindings and timer users qualify
/// the services they need and keep this lease through their last use.
#[derive(Clone)]
pub struct TokioDriver(Arc<Owner>);

struct Owner {
    runtime: Option<Runtime>,
}

impl TryFrom<Runtime> for TokioDriver {
    type Error = Runtime;

    fn try_from(runtime: Runtime) -> Result<Self, Runtime> {
        // A current-thread runtime needs a concurrent block_on to drive I/O
        // and timers. Possession of that runtime is insufficient evidence.
        if runtime.handle().runtime_flavor() != RuntimeFlavor::MultiThread {
            return Err(runtime);
        }
        Ok(Self(Arc::new(Owner {
            runtime: Some(runtime),
        })))
    }
}

impl TokioDriver {
    pub fn handle(&self) -> &Handle {
        self.0.runtime.as_ref().unwrap().handle()
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // Last release can occur on an async thread. Let Tokio retire its
        // infrastructure there without blocking the releasing task.
        self.runtime.take().unwrap().shutdown_background();
    }
}
