#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    None,
    StartGame,
    OpenSettings,
    CloseSettings,
    ResumeGame,
    MainMenu,
    ExitGame,
}
