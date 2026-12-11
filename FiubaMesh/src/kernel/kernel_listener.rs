use crate::kernel::kernel::{Message};

pub trait KernelListener: Send + Sync {
    fn listen(&self, message: Message);
}