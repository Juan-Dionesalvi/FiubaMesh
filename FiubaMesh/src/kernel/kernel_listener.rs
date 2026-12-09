use crate::kernel::kernel::{KernelState, Message};

pub trait KernelListener: Send + Sync {
    fn listen(&self, message: Message);
}