use super::{Action, Row, chip};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Neural {
    pub preset: Option<u32>,
    // Intensity, local structure, local tone, skin structure.
    pub strengths: [u8; 4],
}

const PROFILES: [[u8; 4]; 4] = [
    [50, 45, 35, 100],
    [80, 70, 60, 100],
    [90, 90, 75, 100],
    [100; 4],
];
const NAMES: [&str; 5] = ["Subtle", "Natural", "Realistic", "Maximum", "Custom"];
const PERCENT: [&str; 21] = ["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"];

impl Neural {
    pub fn valid(self) -> bool {
        matches!(self.preset, None | Some(1 | 2))
            && self.strengths.iter().all(|v| *v <= 100 && v % 5 == 0)
    }
    fn profile(self) -> usize {
        PROFILES.iter().position(|p| *p == self.strengths).unwrap_or(PROFILES.len())
    }
    fn mode(self) -> usize {
        match self.preset { Some(1) => 2, Some(2) => 1, _ => 0 }
    }
    pub(super) fn value(self, row: Row) -> &'static str {
        match row {
            Row::NrModel | Row::Neural => ["Off", "Lite", "Full"][self.mode()],
            Row::NrProfile => NAMES[self.profile()],
            Row::NrIntensity => PERCENT[usize::from(self.strengths[0]/5)],
            Row::NrStructure => PERCENT[usize::from(self.strengths[1]/5)],
            Row::NrTone => PERCENT[usize::from(self.strengths[2]/5)],
            Row::NrSkin => PERCENT[usize::from(self.strengths[3]/5)],
            _ => "",
        }
    }
    pub(super) fn change(mut self, row: Row, step: i8) -> Action {
        match row {
            Row::NrModel => {
                let Some(i) = chip(self.mode(), 3, step) else { return Action::Consumed };
                self.preset = [None, Some(2), Some(1)][i];
            }
            Row::NrProfile => {
                let i = self.profile();
                let next = if i == PROFILES.len() {
                    if step < 0 { 3 } else { 0 }
                } else if let Some(n) = chip(i, PROFILES.len(), step) { n }
                else { return Action::Consumed };
                self.strengths = PROFILES[next];
            }
            Row::NrReset if step == 0 => self.strengths = [100; 4],
            _ => {
                let Some(i) = [Row::NrIntensity, Row::NrStructure, Row::NrTone, Row::NrSkin]
                    .iter().position(|r| *r == row) else { return Action::Consumed };
                let Some(n) = chip(usize::from(self.strengths[i]/5), 21, step)
                    else { return Action::Consumed };
                self.strengths[i] = n as u8 * 5;
            }
        }
        Action::Neural(self)
    }
}
