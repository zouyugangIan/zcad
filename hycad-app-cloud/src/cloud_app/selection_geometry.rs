#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionModifier {
    Replace,
    Add,
    Toggle,
}

impl SelectionModifier {
    pub(crate) fn from_str(modifier: &str) -> Self {
        match modifier.to_lowercase().as_str() {
            "add" | "shift" => SelectionModifier::Add,
            "toggle" | "ctrl" | "control" => SelectionModifier::Toggle,
            "replace" | "set" | "" => SelectionModifier::Replace,
            _ => SelectionModifier::Replace,
        }
    }

    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            SelectionModifier::Replace => "replace",
            SelectionModifier::Add => "add",
            SelectionModifier::Toggle => "toggle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoxSelectionMode {
    Window,
    Crossing,
}

impl BoxSelectionMode {
    pub(crate) fn from_mode(mode: &str, start_x: f64, end_x: f64) -> Self {
        match mode.to_lowercase().as_str() {
            "window" => BoxSelectionMode::Window,
            "crossing" => BoxSelectionMode::Crossing,
            _ => {
                if end_x >= start_x {
                    BoxSelectionMode::Window
                } else {
                    BoxSelectionMode::Crossing
                }
            }
        }
    }

    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            BoxSelectionMode::Window => "window",
            BoxSelectionMode::Crossing => "crossing",
        }
    }
}
