#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogMessageType {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogMessage {
    pub text: String,
    pub message_type: LogMessageType,
}

#[derive(Clone, Debug, Default)]
pub struct Logger {
    pub is_listened_to: bool,
    messages: Vec<LogMessage>,
}

impl Logger {
    fn log(&mut self, message_type: LogMessageType, text: impl Into<String>) {
        if self.is_listened_to {
            self.messages.push(LogMessage { text: text.into(), message_type });
        }
    }

    pub fn log_info(&mut self, text: impl Into<String>) {
        self.log(LogMessageType::Info, text);
    }

    pub fn log_warning(&mut self, text: impl Into<String>) {
        self.log(LogMessageType::Warning, text);
    }

    pub fn log_error(&mut self, text: impl Into<String>) {
        self.log(LogMessageType::Error, text);
    }

    pub fn take_log_messages(&mut self) -> Vec<LogMessage> {
        std::mem::take(&mut self.messages)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Logs {
    pub logger: Logger,
    of_the_engine: Vec<LogMessage>,
}

impl Logs {
    pub(crate) fn log_to_the_engine(&mut self, message_type: LogMessageType, text: String) {
        self.of_the_engine.push(LogMessage { text, message_type });
    }

    pub fn take_engine_log(&mut self) -> Vec<LogMessage> {
        std::mem::take(&mut self.of_the_engine)
    }
}
