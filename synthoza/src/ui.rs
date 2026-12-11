use crate::SharedState;
use nice_plug::params::persist::PersistentField;
use nice_plug::util::AtomicF32;
use nice_plug_iced::iced::futures::StreamExt;
use nice_plug_iced::iced::widget::grid::Sizing;
use nice_plug_iced::iced::widget::{column, grid, pick_list, row, slider, text};
use nice_plug_iced::iced::{Element, Length};
use nice_plug_iced::{IcedNiceContext, PersistentState};
use std::convert::identity;
use std::fmt::{Display, Formatter};
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone)]
pub enum Message {
    UpdateGain(f32),
    UpdateWaveType(WaveType),
    UpdateDutyCycle(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveType {
    Sine,
    Pulse,
    Triangle,
}

impl Display for WaveType {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sine => write!(f, "Sine"),
            Self::Pulse => write!(f, "Pulse"),
            Self::Triangle => write!(f, "Triangle"),
        }
    }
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
            Message::UpdateGain(gain) => self.state.gain.set(gain),
            Message::UpdateWaveType(wave_type) => {
                *self.state.wave_type.write().unwrap() = wave_type
            }
            Message::UpdateDutyCycle(cycle) => self.state.duty_cycle.set(cycle),
        }
    }
    pub fn view(&self) -> Element<Message> {
        let wave_type = *self.state.wave_type.read().unwrap();
        let duty_cycle = self.state.duty_cycle.load(Ordering::Relaxed);
        let gain = self.state.gain.load(Ordering::Relaxed);

        let wave_list = [WaveType::Sine, WaveType::Pulse, WaveType::Triangle];
        let wave_type_row = [
            Element::from(text("Wave Type")),
            pick_list(wave_list, Some(wave_type), Message::UpdateWaveType).into(),
        ];
        let duty_cycle_row = match wave_type {
            WaveType::Sine => None,
            _ => Some([
                Element::from(text("Duty Cycle")),
                slider(0.0..=100.0, duty_cycle * 100.0, |cycle| {
                    Message::UpdateDutyCycle(cycle / 100.0)
                })
                .into(),
            ]),
        };
        let gain_row = [
            Element::from(text("Gain")),
            slider(-20.0..=20.0, gain, Message::UpdateGain).into(),
        ];

        grid(
            [Some(wave_type_row), duty_cycle_row, Some(gain_row)]
                .into_iter()
                .filter_map(identity)
                .flat_map(identity),
        )
        .columns(2)
        .spacing(4)
        .height(Sizing::EvenlyDistribute(Length::Shrink))
        .into()
    }
}

pub struct PState {
    pub gain: Arc<AtomicF32>,
    pub wave_type: Arc<RwLock<WaveType>>,
    pub duty_cycle: Arc<AtomicF32>,
}
impl PState {
    pub fn new(shared: &SharedState) -> Self {
        Self {
            gain: shared.gain.clone(),
            wave_type: shared.wave_type.clone(),
            duty_cycle: shared.duty_cycle.clone(),
        }
    }
}
