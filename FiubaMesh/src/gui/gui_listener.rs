use crate::core::{kernel::Message, kernel_listener::KernelListener};
use std::sync::mpsc;

pub(super) struct GuiListener {
    sender: mpsc::Sender<Message>,
}

impl GuiListener {
    
    // Creates a new Gui listener with the given sender end of a channel.
    pub(super) fn new(sender: mpsc::Sender<Message>) -> Self {
        Self { sender }
    }
}

impl KernelListener for GuiListener {
    
    // Listenes to the given message through the channel.
    fn listen(&self, message: Message) {
        let _ = self.sender.send(message);
    }
}
