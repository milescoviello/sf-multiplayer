use super::label::Label;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

#[derive(Clone, Debug, Default)]
pub struct ChatInput {
    pub text: String,
    pub is_activated: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ChatController {
    pub input: ChatInput,
    pub output: Label,
    pub scrollbar: f32,
    listens: bool,
}

impl ChatController {
    pub fn on_enable(&mut self) {
        self.listens = true;
    }

    pub fn on_disable(&mut self) {
        self.listens = false;
    }

    pub fn submit(&mut self, text: &str, now: Clock) {
        if self.listens {
            self.add_to_chat_output(text, now);
        }
    }

    fn add_to_chat_output(&mut self, new_text: &str, now: Clock) {
        self.input.text.clear();
        let Clock { hour, minute, second } = now;
        let before = &self.output.text;
        let text = format!("{before}[<#FFFF80>{hour:02}:{minute:02}:{second:02}</color>] {new_text}\n");
        self.output.set_text(&text);
        self.input.is_activated = true;
        self.scrollbar = 0.0;
    }
}
