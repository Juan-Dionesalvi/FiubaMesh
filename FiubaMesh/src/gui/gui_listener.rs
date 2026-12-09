use std::sync::mpsc;
use crate::kernel::{kernel::{KernelState, Message}, kernel_listener::KernelListener};

pub(super) struct GuiListener {
    sender: mpsc::Sender<Message>,
}

impl GuiListener {
    pub(super) fn new(sender: mpsc::Sender<Message>) -> Self {
        Self { sender }
    }
}

impl KernelListener for GuiListener {
    fn listen(&self, message: Message) {
        let _ = self.sender.send(message);
    }
}