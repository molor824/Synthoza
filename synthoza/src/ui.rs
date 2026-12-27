use std::{fs, io};

use nice_plug_iced::iced::widget::{column, text, text_input};
use nice_plug_iced::iced::{Color, Element};
use nice_plug_iced::{IcedNiceContext, PersistentState};

#[derive(Debug, Clone)]
pub enum Message {
    EditPath(String),
    SubmitPath,
}

pub struct Ui {
    state: PersistentState<PState>,
    ctx: IcedNiceContext,
}

impl Ui {
    pub fn new(state: PersistentState<PState>, ctx: IcedNiceContext) -> Self {
        Self { state, ctx }
    }
    pub fn update(&mut self, msg: Message) {
        match msg {
            Message::EditPath(path) => self.state.path = path,
            Message::SubmitPath => {
                self.state.file_content = fs::read_to_string(&self.state.path);
            }
        }
    }
    pub fn view<'a>(&'a self) -> Element<'a, Message> {
        let input = Element::from(
            text_input(".lua file...", &self.state.path)
                .on_input(Message::EditPath)
                .on_submit(Message::SubmitPath),
        );
        let file = match &self.state.file_content {
            Ok(str) => Element::from(text(str).size(20)),
            Err(e) => Element::from(
                text(format!("{}", e))
                    .size(15)
                    .color(Color::from_rgb8(255, 0, 0)),
            ),
        };
        column![input, file].spacing(20).into()
    }
}

pub struct PState {
    pub path: String,
    pub file_content: io::Result<String>,
}
impl PState {
    pub fn new() -> Self {
        Self {
            path: "".to_string(),
            file_content: Ok("".to_string()),
        }
    }
}
