//! egui front-end for the calculator.
//!
//! The interface is painted directly so the keypad, display and history share
//! one consistent visual language in both the dark and the light theme.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Color32, Context, CursorIcon, Event, FontFamily, FontId, Frame, Galley,
    Key, Layout, Margin, Pos2, Rect, Response, RichText, Rounding, ScrollArea, Sense, Stroke, Ui,
    pos2, vec2,
};

use crate::calc::{AngleMode, Calculator, Constant, HistoryEntry, MathFunction};

const WINDOW_WIDTH_OPEN: f32 = 1000.0;
const WINDOW_WIDTH_CLOSED: f32 = 540.0;
const WINDOW_HEIGHT: f32 = 724.0;
const WINDOW_SIZE_FIX_ATTEMPTS: u8 = 5;

const OUTER_MARGIN_X: f32 = 28.0;
const OUTER_MARGIN_Y: f32 = 16.0;
const HEADER_GAP: f32 = 10.0;
const CARD_GAP: f32 = 20.0;
const CARD_PADDING: f32 = 20.0;
const LEFT_CARD_WIDTH: f32 = 480.0;
const RIGHT_CARD_WIDTH: f32 = 440.0;
const LEFT_INNER_WIDTH: f32 = LEFT_CARD_WIDTH - 2.0 * CARD_PADDING;
const RIGHT_INNER_WIDTH: f32 = RIGHT_CARD_WIDTH - 2.0 * CARD_PADDING;
const DISPLAY_HEIGHT: f32 = 108.0;
const SECTION_GAP: f32 = 8.0;
const MEMORY_ROW_HEIGHT: f32 = 28.0;
const MEMORY_GAP_X: f32 = 8.0;
const MEMORY_POPUP_WIDTH: f32 = 372.0;
const MEMORY_POPUP_PADDING: f32 = 14.0;
const MEMORY_POPUP_INNER_WIDTH: f32 = MEMORY_POPUP_WIDTH - 2.0 * MEMORY_POPUP_PADDING;
const MEMORY_POPUP_GAP: f32 = 6.0;
const MEMORY_POPUP_HEADER_HEIGHT: f32 = 26.0;
const MEMORY_POPUP_LIST_MAX_HEIGHT: f32 = 238.0;
const MEMORY_ITEM_HEIGHT: f32 = 34.0;
const MEMORY_ITEM_GAP: f32 = 6.0;
const ANGLE_ROW_HEIGHT: f32 = 26.0;
const SCIENCE_GAP_X: f32 = 7.0;
const SCIENCE_GAP_Y: f32 = 6.0;
const SCIENCE_KEY_HEIGHT: f32 = 32.0;
const SCIENCE_KEYPAD_HEIGHT: f32 = 4.0 * SCIENCE_KEY_HEIGHT + 3.0 * SCIENCE_GAP_Y;
const KEYPAD_GAP_X: f32 = 8.0;
const KEYPAD_GAP_Y: f32 = 6.0;
const KEY_HEIGHT: f32 = 46.0;
const KEYPAD_HEIGHT: f32 = 5.0 * KEY_HEIGHT + 4.0 * KEYPAD_GAP_Y;
const CARD_INNER_HEIGHT: f32 = DISPLAY_HEIGHT
    + SECTION_GAP
    + MEMORY_ROW_HEIGHT
    + SECTION_GAP
    + ANGLE_ROW_HEIGHT
    + SECTION_GAP
    + SCIENCE_KEYPAD_HEIGHT
    + SECTION_GAP
    + KEYPAD_HEIGHT;
const CARD_HEIGHT: f32 = CARD_INNER_HEIGHT + 2.0 * CARD_PADDING;
const MAIN_ROW_WIDTH_OPEN: f32 = LEFT_CARD_WIDTH + CARD_GAP + RIGHT_CARD_WIDTH;
const HISTORY_TITLE_HEIGHT: f32 = 28.0;
const HISTORY_FOOTER_HEIGHT: f32 = 18.0;
const HISTORY_ITEM_HEIGHT: f32 = 62.0;
const HISTORY_GAP: f32 = 10.0;
const HISTORY_LIST_HEIGHT: f32 =
    CARD_INNER_HEIGHT - HISTORY_TITLE_HEIGHT - HISTORY_FOOTER_HEIGHT - 2.0 * HISTORY_GAP;
const THEME_BUTTON_SIZE: [f32; 2] = [142.0, 34.0];
const HISTORY_BUTTON_WIDTH: f32 = 110.0;
const HEADER_BUTTON_HEIGHT: f32 = 34.0;
const ANGLE_BUTTON_SIZE: [f32; 2] = [46.0, 24.0];

const KEY_ROWS: [[(&str, KeyKind); 4]; 5] = [
    [
        ("AC", KeyKind::Function),
        ("⌫", KeyKind::Function),
        ("%", KeyKind::Function),
        ("÷", KeyKind::Operator),
    ],
    [
        ("7", KeyKind::Digit),
        ("8", KeyKind::Digit),
        ("9", KeyKind::Digit),
        ("×", KeyKind::Operator),
    ],
    [
        ("4", KeyKind::Digit),
        ("5", KeyKind::Digit),
        ("6", KeyKind::Digit),
        ("−", KeyKind::Operator),
    ],
    [
        ("1", KeyKind::Digit),
        ("2", KeyKind::Digit),
        ("3", KeyKind::Digit),
        ("+", KeyKind::Operator),
    ],
    [
        ("±", KeyKind::Function),
        ("0", KeyKind::Digit),
        (",", KeyKind::Digit),
        ("=", KeyKind::Equals),
    ],
];

const MEMORY_ACTIONS: [(&str, MemoryAction, &str); 6] = [
    ("M", MemoryAction::List, "Список сохранённых значений"),
    ("MC", MemoryAction::Clear, "Очистить всю память (Ctrl+L)"),
    (
        "MR",
        MemoryAction::Recall,
        "Вызвать последнее значение (Ctrl+R)",
    ),
    (
        "M+",
        MemoryAction::Add,
        "Прибавить к последнему значению (Ctrl+P)",
    ),
    (
        "M−",
        MemoryAction::Subtract,
        "Вычесть из последнего значения (Ctrl+Q)",
    ),
    (
        "MS",
        MemoryAction::Store,
        "Сохранить новое значение (Ctrl+M)",
    ),
];

const SCIENCE_KEY_ROWS: [[(&str, ScienceKey); 5]; 4] = [
    [
        ("sin", ScienceKey::Function(MathFunction::Sin)),
        ("cos", ScienceKey::Function(MathFunction::Cos)),
        ("tan", ScienceKey::Function(MathFunction::Tan)),
        ("ln", ScienceKey::Function(MathFunction::Ln)),
        ("log", ScienceKey::Function(MathFunction::Log10)),
    ],
    [
        ("asin", ScienceKey::Function(MathFunction::Asin)),
        ("acos", ScienceKey::Function(MathFunction::Acos)),
        ("atan", ScienceKey::Function(MathFunction::Atan)),
        ("√", ScienceKey::Function(MathFunction::Sqrt)),
        ("³√", ScienceKey::Function(MathFunction::Cbrt)),
    ],
    [
        ("x²", ScienceKey::Square),
        ("x^y", ScienceKey::Power),
        ("1/x", ScienceKey::Reciprocal),
        ("|x|", ScienceKey::Function(MathFunction::Abs)),
        ("n!", ScienceKey::Factorial),
    ],
    [
        ("(", ScienceKey::OpenParen),
        (")", ScienceKey::CloseParen),
        ("π", ScienceKey::Pi),
        ("e", ScienceKey::Euler),
        ("10^x", ScienceKey::TenPower),
    ],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyKind {
    Digit,
    Function,
    Operator,
    Equals,
    Science,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HistoryAction {
    None,
    Use(usize),
    Clear,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyAction {
    Digit(char),
    Decimal,
    Operator(char),
    Percent,
    Equals,
    Backspace,
    Clear,
    OpenParen,
    CloseParen,
    Factorial,
    MemoryClear,
    MemoryRecall,
    MemoryAdd,
    MemorySubtract,
    MemoryStore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemoryAction {
    List,
    Clear,
    Recall,
    Add,
    Subtract,
    Store,
}

#[derive(Debug, Clone, Copy)]
enum ScienceKey {
    Function(MathFunction),
    Square,
    Power,
    Reciprocal,
    Factorial,
    OpenParen,
    CloseParen,
    Pi,
    Euler,
    TenPower,
}

#[derive(Debug, Clone, Copy, Default)]
struct HeaderActions {
    toggle_theme: bool,
    toggle_history: bool,
}

#[derive(Debug, Clone, Copy)]
struct Palette {
    bg: Color32,
    card: Color32,
    card_border: Color32,
    display: Color32,
    display_border: Color32,
    text: Color32,
    muted: Color32,
    faint: Color32,
    digit: Color32,
    digit_hover: Color32,
    digit_press: Color32,
    function: Color32,
    function_hover: Color32,
    function_press: Color32,
    science: Color32,
    science_hover: Color32,
    science_press: Color32,
    science_text: Color32,
    operator: Color32,
    operator_hover: Color32,
    operator_press: Color32,
    operator_text: Color32,
    accent: Color32,
    accent_hover: Color32,
    accent_press: Color32,
    on_accent: Color32,
    history_item: Color32,
    history_hover: Color32,
    error: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(11, 13, 18),
            card: Color32::from_rgb(20, 24, 33),
            card_border: Color32::from_rgb(36, 43, 55),
            display: Color32::from_rgb(13, 17, 24),
            display_border: Color32::from_rgb(30, 38, 50),
            text: Color32::from_rgb(244, 247, 251),
            muted: Color32::from_rgb(139, 148, 167),
            faint: Color32::from_rgb(92, 103, 122),
            digit: Color32::from_rgb(29, 37, 50),
            digit_hover: Color32::from_rgb(39, 49, 66),
            digit_press: Color32::from_rgb(22, 28, 38),
            function: Color32::from_rgb(42, 51, 66),
            function_hover: Color32::from_rgb(53, 64, 82),
            function_press: Color32::from_rgb(32, 39, 51),
            science: Color32::from_rgb(25, 37, 51),
            science_hover: Color32::from_rgb(34, 51, 70),
            science_press: Color32::from_rgb(18, 27, 38),
            science_text: Color32::from_rgb(190, 205, 225),
            operator: Color32::from_rgb(58, 42, 18),
            operator_hover: Color32::from_rgb(74, 54, 22),
            operator_press: Color32::from_rgb(44, 31, 11),
            operator_text: Color32::from_rgb(255, 176, 32),
            accent: Color32::from_rgb(255, 159, 10),
            accent_hover: Color32::from_rgb(255, 174, 46),
            accent_press: Color32::from_rgb(232, 140, 0),
            on_accent: Color32::from_rgb(26, 18, 5),
            history_item: Color32::from_rgb(26, 32, 43),
            history_hover: Color32::from_rgb(33, 42, 56),
            error: Color32::from_rgb(255, 107, 107),
        }
    }

    fn light() -> Self {
        Self {
            bg: Color32::from_rgb(238, 241, 246),
            card: Color32::from_rgb(255, 255, 255),
            card_border: Color32::from_rgb(221, 227, 236),
            display: Color32::from_rgb(244, 246, 250),
            display_border: Color32::from_rgb(227, 232, 240),
            text: Color32::from_rgb(27, 35, 48),
            muted: Color32::from_rgb(110, 120, 138),
            faint: Color32::from_rgb(154, 164, 180),
            digit: Color32::from_rgb(243, 245, 249),
            digit_hover: Color32::from_rgb(232, 236, 243),
            digit_press: Color32::from_rgb(220, 226, 235),
            function: Color32::from_rgb(230, 235, 243),
            function_hover: Color32::from_rgb(217, 225, 236),
            function_press: Color32::from_rgb(204, 214, 228),
            science: Color32::from_rgb(238, 244, 251),
            science_hover: Color32::from_rgb(224, 235, 247),
            science_press: Color32::from_rgb(211, 224, 238),
            science_text: Color32::from_rgb(46, 72, 100),
            operator: Color32::from_rgb(255, 234, 203),
            operator_hover: Color32::from_rgb(255, 222, 176),
            operator_press: Color32::from_rgb(247, 208, 148),
            operator_text: Color32::from_rgb(164, 85, 0),
            accent: Color32::from_rgb(255, 159, 10),
            accent_hover: Color32::from_rgb(255, 174, 46),
            accent_press: Color32::from_rgb(232, 140, 0),
            on_accent: Color32::from_rgb(32, 21, 4),
            history_item: Color32::from_rgb(245, 247, 251),
            history_hover: Color32::from_rgb(237, 241, 247),
            error: Color32::from_rgb(209, 67, 67),
        }
    }
}

pub struct RustCalcApp {
    calculator: Calculator,
    dark: bool,
    history_open: bool,
    memory_panel_open: bool,
    applied_theme: Option<bool>,
    size_fix_attempts: u8,
}

impl RustCalcApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self {
            calculator: Calculator::new(),
            dark: true,
            history_open: false,
            memory_panel_open: false,
            applied_theme: None,
            size_fix_attempts: 0,
        };
        app.apply_theme(&cc.egui_ctx);
        app
    }

    fn palette(&self) -> Palette {
        if self.dark {
            Palette::dark()
        } else {
            Palette::light()
        }
    }

    fn apply_theme(&mut self, ctx: &Context) {
        if self.applied_theme == Some(self.dark) {
            return;
        }
        let palette = self.palette();
        apply_visuals(ctx, self.dark, &palette);
        self.applied_theme = Some(self.dark);
    }

    /// Some Windows setups report scale factor 1.0 while the window is being
    /// created and only later switch to the real DPI (for example 125%). The
    /// initial size then ends up 1.25x too small in UI points. Once egui knows
    /// the real scale, request the intended inner size in points again.
    fn fix_window_size(&mut self, ctx: &Context) {
        if self.size_fix_attempts >= WINDOW_SIZE_FIX_ATTEMPTS {
            return;
        }

        let target_width = if self.history_open {
            WINDOW_WIDTH_OPEN
        } else {
            WINDOW_WIDTH_CLOSED
        };
        let current = ctx.screen_rect().size();
        if (current.x - target_width).abs() < 0.5 && (current.y - WINDOW_HEIGHT).abs() < 0.5 {
            self.size_fix_attempts = WINDOW_SIZE_FIX_ATTEMPTS;
            return;
        }

        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(
            target_width,
            WINDOW_HEIGHT,
        )));
        self.size_fix_attempts += 1;
        ctx.request_repaint();
    }

    /// Resize the window when the history panel is shown or hidden. The window
    /// is centered around its previous horizontal center so the calculator card
    /// does not jump to a screen edge.
    fn resize_window_for_history(&self, ctx: &Context) {
        let target_width = if self.history_open {
            WINDOW_WIDTH_OPEN
        } else {
            WINDOW_WIDTH_CLOSED
        };

        let viewport = ctx.input(|input| input.viewport().clone());
        let current_inner_width = ctx.screen_rect().width();
        let mut position = None;

        if let (Some(outer), Some(monitor_size)) = (viewport.outer_rect, viewport.monitor_size)
            && outer.left() >= 0.0
        {
            let chrome_width = (outer.width() - current_inner_width).max(0.0);
            let target_outer_width = target_width + chrome_width;
            let max_x = (monitor_size.x - target_outer_width).max(0.0);
            let x = (outer.center().x - target_outer_width / 2.0).clamp(0.0, max_x);
            position = Some(pos2(x, outer.top()));
        }

        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(
            target_width,
            WINDOW_HEIGHT,
        )));
        if let Some(position) = position {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
        }
        ctx.request_repaint();
    }

    fn handle_keyboard(&mut self, ctx: &Context) {
        let actions = ctx.input(|input| keyboard_actions(&input.events));

        for action in actions {
            match action {
                KeyAction::Digit(digit) => self.calculator.digit(digit),
                KeyAction::Decimal => self.calculator.decimal(),
                KeyAction::Operator(operator) => self.calculator.operator(operator),
                KeyAction::Percent => self.calculator.percent(),
                KeyAction::Equals => self.calculator.equals(),
                KeyAction::Backspace => self.calculator.backspace(),
                KeyAction::Clear => self.calculator.clear(),
                KeyAction::OpenParen => self.calculator.open_paren(),
                KeyAction::CloseParen => self.calculator.close_paren(),
                KeyAction::Factorial => self.calculator.factorial(),
                KeyAction::MemoryClear => self.calculator.memory_clear(),
                KeyAction::MemoryRecall => self.calculator.memory_recall(),
                KeyAction::MemoryAdd => self.calculator.memory_add(),
                KeyAction::MemorySubtract => self.calculator.memory_subtract(),
                KeyAction::MemoryStore => self.calculator.memory_store(),
            }
        }
    }
}

fn keyboard_actions(events: &[Event]) -> Vec<KeyAction> {
    let mut actions = Vec::new();

    for event in events {
        match event {
            Event::Text(text) => {
                for char in text.chars() {
                    match char {
                        '0'..='9' => actions.push(KeyAction::Digit(char)),
                        ',' | '.' => actions.push(KeyAction::Decimal),
                        '+' => actions.push(KeyAction::Operator('+')),
                        '-' | '−' => actions.push(KeyAction::Operator('−')),
                        '*' | '×' => actions.push(KeyAction::Operator('×')),
                        '/' | '÷' => actions.push(KeyAction::Operator('÷')),
                        '^' => actions.push(KeyAction::Operator('^')),
                        '=' => actions.push(KeyAction::Equals),
                        '%' => actions.push(KeyAction::Percent),
                        '(' => actions.push(KeyAction::OpenParen),
                        ')' => actions.push(KeyAction::CloseParen),
                        '!' => actions.push(KeyAction::Factorial),
                        _ => {}
                    }
                }
            }
            Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } => {
                if modifiers.ctrl || modifiers.command {
                    // Windows Calculator memory shortcuts.
                    if !modifiers.alt && !repeat {
                        match key {
                            Key::M => actions.push(KeyAction::MemoryStore),
                            Key::P => actions.push(KeyAction::MemoryAdd),
                            Key::Q => actions.push(KeyAction::MemorySubtract),
                            Key::R => actions.push(KeyAction::MemoryRecall),
                            Key::L => actions.push(KeyAction::MemoryClear),
                            _ => {}
                        }
                    }
                } else if !modifiers.alt {
                    match key {
                        Key::Enter if !repeat => actions.push(KeyAction::Equals),
                        Key::Backspace => actions.push(KeyAction::Backspace),
                        Key::Escape | Key::Delete => actions.push(KeyAction::Clear),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    actions
}

impl eframe::App for RustCalcApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.fix_window_size(ctx);
        self.handle_keyboard(ctx);

        let palette = self.palette();
        let mut header_actions = HeaderActions::default();
        let mut history_action = HistoryAction::None;
        let history_visible = self.history_open;
        let memory_panel_open = self.memory_panel_open;
        let mut memory_list_rect = None;
        let mut toggle_memory_panel = false;

        // If the window has not finished widening yet, keep showing only the
        // calculator instead of clipping the history card.
        let content_width = ctx.screen_rect().width() - 2.0 * OUTER_MARGIN_X;
        let show_history = history_visible && content_width >= MAIN_ROW_WIDTH_OPEN - 0.5;

        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(palette.bg)
                    .inner_margin(Margin::symmetric(OUTER_MARGIN_X, OUTER_MARGIN_Y)),
            )
            .show(ctx, |ui| {
                header_actions = draw_header(ui, &palette, self.dark, history_visible);
                ui.add_space(HEADER_GAP);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = CARD_GAP;
                    let (list_rect, toggle_panel) =
                        calculator_card(ui, &mut self.calculator, &palette, memory_panel_open);
                    memory_list_rect = list_rect;
                    toggle_memory_panel = toggle_panel;
                    if show_history {
                        history_action = history_card(ui, &self.calculator, &palette);
                    }
                });
            });

        if header_actions.toggle_theme {
            self.dark = !self.dark;
            ctx.request_repaint();
        }

        let mut toggle_history = header_actions.toggle_history;
        match history_action {
            HistoryAction::None => {}
            HistoryAction::Use(index) => self.calculator.use_history(index),
            HistoryAction::Clear => self.calculator.clear_history(),
            HistoryAction::Toggle => toggle_history = !toggle_history,
        }

        if toggle_history {
            self.history_open = !self.history_open;
            self.resize_window_for_history(ctx);
        }

        if toggle_memory_panel {
            self.memory_panel_open = !self.memory_panel_open;
        }

        if self.memory_panel_open
            && let Some(anchor) = memory_list_rect
            && memory_popup(ctx, anchor, &mut self.calculator, &palette)
        {
            self.memory_panel_open = false;
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let background = self.palette().bg;
        [
            background.r() as f32 / 255.0,
            background.g() as f32 / 255.0,
            background.b() as f32 / 255.0,
            1.0,
        ]
    }
}

fn apply_visuals(ctx: &Context, dark: bool, palette: &Palette) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.card;
    visuals.extreme_bg_color = palette.display;
    visuals.faint_bg_color = palette.card;
    visuals.error_fg_color = palette.error;
    visuals.warn_fg_color = palette.accent;
    visuals.hyperlink_color = palette.accent;
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.on_accent);

    visuals.widgets.noninteractive.bg_fill = palette.card;
    visuals.widgets.noninteractive.weak_bg_fill = palette.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.card_border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text);

    visuals.widgets.inactive.bg_fill = palette.function;
    visuals.widgets.inactive.weak_bg_fill = palette.function;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);

    visuals.widgets.hovered.bg_fill = palette.function_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.function_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text);

    visuals.widgets.active.bg_fill = palette.function_press;
    visuals.widgets.active.weak_bg_fill = palette.function_press;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.text);

    ctx.set_visuals(visuals);
}

fn draw_header(ui: &mut Ui, palette: &Palette, dark: bool, history_open: bool) -> HeaderActions {
    let mut actions = HeaderActions::default();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

        let (logo_rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(logo_rect, Rounding::same(11.0), palette.accent);
        let center = logo_rect.center();
        for offset in [-4.0, 4.0] {
            painter.rect_filled(
                Rect::from_center_size(pos2(center.x, center.y + offset), vec2(16.0, 3.0)),
                Rounding::same(1.5),
                palette.on_accent,
            );
        }

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add(
                egui::Label::new(
                    RichText::new("Калькулятор")
                        .size(22.0)
                        .color(palette.text)
                        .strong(),
                )
                .selectable(false),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("Rust  ·  egui")
                        .size(11.5)
                        .color(palette.muted),
                )
                .selectable(false),
            );
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme_button(ui, palette, dark).clicked() {
                actions.toggle_theme = true;
            }
            if history_toggle_button(ui, palette, history_open).clicked() {
                actions.toggle_history = true;
            }
        });
    });

    actions
}

fn history_toggle_button(ui: &mut Ui, palette: &Palette, open: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(HISTORY_BUTTON_WIDTH, HEADER_BUTTON_HEIGHT),
        Sense::click(),
    );
    let hovered = response.hovered();

    let (fill, border, text_color) = if open {
        let fill = if hovered {
            palette.operator_hover
        } else {
            palette.operator
        };
        (fill, palette.operator_hover, palette.operator_text)
    } else {
        let fill = if hovered {
            palette.function_hover
        } else {
            palette.card
        };
        (fill, palette.card_border, palette.text)
    };

    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(17.0), fill);
    painter.rect_stroke(rect, Rounding::same(17.0), Stroke::new(1.0_f32, border));
    painter.text(
        pos2(rect.left() + 15.0, rect.center().y),
        Align2::LEFT_CENTER,
        "История",
        FontId::new(13.0, FontFamily::Proportional),
        text_color,
    );

    // Chevron: to the right while open (collapse), to the left while hidden.
    let center_x = rect.right() - 17.0;
    let center_y = rect.center().y;
    let (tip_x, base_x) = if open {
        (center_x + 3.0, center_x - 3.0)
    } else {
        (center_x - 3.0, center_x + 3.0)
    };
    let stroke = Stroke::new(1.7_f32, text_color);
    painter.line_segment(
        [pos2(base_x, center_y - 5.0), pos2(tip_x, center_y)],
        stroke,
    );
    painter.line_segment(
        [pos2(tip_x, center_y), pos2(base_x, center_y + 5.0)],
        stroke,
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if open {
            "Свернуть историю"
        } else {
            "Показать историю"
        })
}

fn theme_button(ui: &mut Ui, palette: &Palette, dark: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(THEME_BUTTON_SIZE[0], THEME_BUTTON_SIZE[1]),
        Sense::click(),
    );
    let hovered = response.hovered();
    let fill = if hovered {
        palette.function_hover
    } else {
        palette.card
    };
    let painter = ui.painter();

    painter.rect_filled(rect, Rounding::same(17.0), fill);
    painter.rect_stroke(
        rect,
        Rounding::same(17.0),
        Stroke::new(1.0_f32, palette.card_border),
    );

    let icon_center = pos2(rect.left() + 20.0, rect.center().y);
    if dark {
        // The action switches to the light theme: draw a sun.
        painter.circle_filled(icon_center, 5.4, palette.accent);
        for index in 0..8 {
            let angle = index as f32 * std::f32::consts::TAU / 8.0;
            let direction = vec2(angle.cos(), angle.sin());
            painter.line_segment(
                [
                    icon_center + direction * 8.2,
                    icon_center + direction * 10.6,
                ],
                Stroke::new(1.6_f32, palette.accent),
            );
        }
    } else {
        // The action switches to the dark theme: draw a crescent moon.
        painter.circle_filled(icon_center, 6.2, palette.text);
        painter.circle_filled(icon_center + vec2(3.3, -1.9), 5.5, fill);
    }

    painter.text(
        pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        if dark {
            "Светлая тема"
        } else {
            "Тёмная тема"
        },
        FontId::new(13.0, FontFamily::Proportional),
        palette.text,
    );

    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn calculator_card(
    ui: &mut Ui,
    calculator: &mut Calculator,
    palette: &Palette,
    memory_panel_open: bool,
) -> (Option<Rect>, bool) {
    let mut memory_list_rect = None;
    let mut toggle_memory_panel = false;

    ui.allocate_ui_with_layout(
        vec2(LEFT_CARD_WIDTH, CARD_HEIGHT),
        Layout::top_down(Align::Min),
        |ui| {
            Frame::none()
                .fill(palette.card)
                .stroke(Stroke::new(1.0_f32, palette.card_border))
                .rounding(Rounding::same(24.0))
                .inner_margin(Margin::same(CARD_PADDING))
                .show(ui, |ui| {
                    // Vertical gaps below are managed explicitly. Without this,
                    // egui's default item spacing is added on top of every
                    // `add_space` and the card grows past the window edge.
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_min_size(vec2(LEFT_INNER_WIDTH, CARD_INNER_HEIGHT));
                    draw_display(ui, calculator, palette);
                    ui.add_space(SECTION_GAP);
                    let (list_rect, toggle_panel) =
                        draw_memory_row(ui, calculator, palette, memory_panel_open);
                    memory_list_rect = list_rect;
                    toggle_memory_panel = toggle_panel;
                    ui.add_space(SECTION_GAP);
                    draw_angle_row(ui, calculator, palette);
                    ui.add_space(SECTION_GAP);
                    draw_science_keypad(ui, calculator, palette);
                    ui.add_space(SECTION_GAP);
                    draw_keypad(ui, calculator, palette);
                });
        },
    );

    (memory_list_rect, toggle_memory_panel)
}

fn draw_memory_row(
    ui: &mut Ui,
    calculator: &mut Calculator,
    palette: &Palette,
    memory_panel_open: bool,
) -> (Option<Rect>, bool) {
    let button_width = (LEFT_INNER_WIDTH - 5.0 * MEMORY_GAP_X) / 6.0;
    let has_memory = calculator.has_memory();
    let has_value = calculator.can_use_memory();
    let mut list_rect = None;
    let mut toggle_panel = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = MEMORY_GAP_X;
        for &(label, action, tooltip) in &MEMORY_ACTIONS {
            let enabled = match action {
                MemoryAction::List => true,
                MemoryAction::Clear | MemoryAction::Recall => has_memory,
                MemoryAction::Add | MemoryAction::Subtract | MemoryAction::Store => has_value,
            };
            let active = action == MemoryAction::List && memory_panel_open;
            let response = memory_button(
                ui,
                label,
                tooltip,
                enabled,
                active,
                palette,
                vec2(button_width, MEMORY_ROW_HEIGHT),
            );
            if action == MemoryAction::List {
                list_rect = Some(response.rect);
            }
            if !response.clicked() {
                continue;
            }

            match action {
                MemoryAction::List => toggle_panel = true,
                MemoryAction::Clear => calculator.memory_clear(),
                MemoryAction::Recall => calculator.memory_recall(),
                MemoryAction::Add => calculator.memory_add(),
                MemoryAction::Subtract => calculator.memory_subtract(),
                MemoryAction::Store => calculator.memory_store(),
            }
        }
    });

    (list_rect, toggle_panel)
}

fn memory_button(
    ui: &mut Ui,
    label: &str,
    tooltip: &str,
    enabled: bool,
    active: bool,
    palette: &Palette,
    size: egui::Vec2,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();

    let painter = ui.painter();
    let fill = if pressed {
        if active {
            palette.operator_press
        } else {
            palette.function_press
        }
    } else if hovered {
        if active {
            palette.operator_hover
        } else {
            palette.function_hover
        }
    } else if active {
        palette.operator
    } else {
        palette.history_item
    };
    painter.rect_filled(rect, Rounding::same(9.0), fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(13.5, FontFamily::Proportional),
        if !enabled {
            palette.faint
        } else if active {
            palette.operator_text
        } else {
            palette.text
        },
    );

    let response = if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };
    response.on_hover_text(tooltip)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemoryEntryAction {
    None,
    Recall,
    Delete,
}

/// Popup with all stored memory values. Returns `true` when it should close.
fn memory_popup(
    ctx: &Context,
    anchor: Rect,
    calculator: &mut Calculator,
    palette: &Palette,
) -> bool {
    let entries = calculator.memory_entries();
    let mut close = false;
    let mut remove_index = None;
    let mut recall_index = None;
    let mut clear_all = false;

    let screen = ctx.screen_rect();
    let max_x = (screen.right() - MEMORY_POPUP_WIDTH - 8.0).max(screen.left() + 8.0);
    let popup_pos = pos2(
        anchor.left().clamp(screen.left() + 8.0, max_x),
        anchor.bottom() + MEMORY_POPUP_GAP,
    );

    let response = egui::Area::new(egui::Id::new("memory_list_popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(popup_pos)
        .show(ctx, |ui| {
            Frame::none()
                .fill(palette.card)
                .stroke(Stroke::new(1.0_f32, palette.card_border))
                .rounding(Rounding::same(18.0))
                .inner_margin(Margin::same(MEMORY_POPUP_PADDING))
                .shadow(egui::epaint::Shadow {
                    offset: vec2(0.0, 8.0),
                    blur: 24.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(96),
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_width(MEMORY_POPUP_INNER_WIDTH);

                    ui.allocate_ui_with_layout(
                        vec2(MEMORY_POPUP_INNER_WIDTH, MEMORY_POPUP_HEADER_HEIGHT),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new("Память")
                                    .size(16.5)
                                    .color(palette.text)
                                    .strong(),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(memory_count_label(entries.len()))
                                    .size(12.0)
                                    .color(palette.muted),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if popup_close_button(ui, palette).clicked() {
                                    close = true;
                                }
                                let clear_button = egui::Button::new(
                                    RichText::new("Очистить").size(12.5).color(palette.muted),
                                )
                                .frame(false);
                                if ui
                                    .add_enabled(!entries.is_empty(), clear_button)
                                    .on_hover_text("Очистить всю память")
                                    .clicked()
                                {
                                    clear_all = true;
                                }
                            });
                        },
                    );

                    ui.add_space(8.0);

                    if entries.is_empty() {
                        ui.allocate_ui_with_layout(
                            vec2(MEMORY_POPUP_INNER_WIDTH, 66.0),
                            Layout::top_down(Align::Center),
                            |ui| {
                                ui.add_space(14.0);
                                ui.label(
                                    RichText::new("Память пуста").size(14.5).color(palette.text),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Нажмите MS, чтобы сохранить значение")
                                        .size(11.5)
                                        .color(palette.muted),
                                );
                            },
                        );
                    } else {
                        ScrollArea::vertical()
                            .id_salt("memory_list_scroll")
                            .max_height(MEMORY_POPUP_LIST_MAX_HEIGHT)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = MEMORY_ITEM_GAP;
                                for (index, text) in entries.iter().enumerate() {
                                    match memory_entry_row(ui, index, text, palette) {
                                        MemoryEntryAction::None => {}
                                        MemoryEntryAction::Recall => recall_index = Some(index),
                                        MemoryEntryAction::Delete => remove_index = Some(index),
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Клик по значению подставляет его в выражение")
                                .size(11.0)
                                .color(palette.faint),
                        );
                    }
                });
        });

    let popup_rect = response.response.rect;
    let clicked_outside = ctx.input(|input| {
        input.pointer.any_click()
            && input.pointer.latest_pos().is_some_and(|position| {
                !popup_rect.contains(position) && !anchor.contains(position)
            })
    });

    if let Some(index) = recall_index {
        calculator.memory_recall_at(index);
        close = true;
    }
    if let Some(index) = remove_index {
        calculator.memory_remove(index);
    }
    if clear_all {
        calculator.memory_clear();
    }

    close || clicked_outside
}

fn memory_count_label(count: usize) -> String {
    let word = match count % 100 {
        11..=14 => "значений",
        _ => match count % 10 {
            1 => "значение",
            2..=4 => "значения",
            _ => "значений",
        },
    };
    format!("{count} {word}")
}

fn popup_close_button(ui: &mut Ui, palette: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();

    if hovered {
        painter.rect_filled(rect, Rounding::same(8.0), palette.function_hover);
    }
    let center = rect.center();
    let stroke = Stroke::new(1.6_f32, if hovered { palette.text } else { palette.muted });
    painter.line_segment(
        [
            pos2(center.x - 3.5, center.y - 3.5),
            pos2(center.x + 3.5, center.y + 3.5),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(center.x - 3.5, center.y + 3.5),
            pos2(center.x + 3.5, center.y - 3.5),
        ],
        stroke,
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Закрыть список")
}

fn memory_entry_row(ui: &mut Ui, index: usize, text: &str, palette: &Palette) -> MemoryEntryAction {
    let width = ui.available_width();
    let (_auto_id, row_rect) = ui.allocate_space(vec2(width, MEMORY_ITEM_HEIGHT));
    let delete_rect = Rect::from_min_size(
        pos2(row_rect.right() - 32.0, row_rect.top() + 2.0),
        vec2(28.0, MEMORY_ITEM_HEIGHT - 4.0),
    );
    let value_rect = Rect::from_min_max(row_rect.min, pos2(delete_rect.left(), row_rect.bottom()));

    let value_response = ui.interact(
        value_rect,
        ui.make_persistent_id(("memory_value", index)),
        Sense::click(),
    );
    let delete_response = ui.interact(
        delete_rect,
        ui.make_persistent_id(("memory_delete", index)),
        Sense::click(),
    );
    let hovered = value_response.hovered() || delete_response.hovered();

    let painter = ui.painter();
    painter.rect_filled(
        row_rect,
        Rounding::same(10.0),
        if hovered {
            palette.history_hover
        } else {
            palette.history_item
        },
    );

    let max_text_width = (value_rect.width() - 24.0).max(20.0);
    let galley = fit_galley(painter, text, 15.0, 10.5, max_text_width, palette.text);
    let text_position = pos2(
        value_rect.left() + 12.0,
        row_rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_position, galley, palette.text);

    let delete_center = delete_rect.center();
    let delete_color = if delete_response.hovered() {
        palette.error
    } else {
        palette.muted
    };
    let stroke = Stroke::new(1.6_f32, delete_color);
    painter.line_segment(
        [
            pos2(delete_center.x - 3.6, delete_center.y - 3.6),
            pos2(delete_center.x + 3.6, delete_center.y + 3.6),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(delete_center.x - 3.6, delete_center.y + 3.6),
            pos2(delete_center.x + 3.6, delete_center.y - 3.6),
        ],
        stroke,
    );

    if delete_response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Удалить значение")
        .clicked()
    {
        return MemoryEntryAction::Delete;
    }
    if value_response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Подставить значение")
        .clicked()
    {
        return MemoryEntryAction::Recall;
    }
    MemoryEntryAction::None
}

fn draw_angle_row(ui: &mut Ui, calculator: &mut Calculator, palette: &Palette) {
    ui.allocate_ui_with_layout(
        vec2(LEFT_INNER_WIDTH, ANGLE_ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add(
                egui::Label::new(RichText::new("Угол").size(12.5).color(palette.muted))
                    .selectable(false),
            );
            ui.add_space(2.0);

            for (mode, label, tooltip) in [
                (AngleMode::Degrees, "DEG", "Градусы"),
                (AngleMode::Radians, "RAD", "Радианы"),
            ] {
                if angle_button(ui, label, calculator.angle_mode() == mode, tooltip, palette)
                    .clicked()
                {
                    calculator.set_angle_mode(mode);
                }
            }
        },
    );
}

fn angle_button(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    tooltip: &str,
    palette: &Palette,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ANGLE_BUTTON_SIZE[0], ANGLE_BUTTON_SIZE[1]),
        Sense::click(),
    );
    let hovered = response.hovered();

    let (fill, text_color) = if selected {
        (
            if hovered {
                palette.accent_hover
            } else {
                palette.accent
            },
            palette.on_accent,
        )
    } else {
        (
            if hovered {
                palette.function_hover
            } else {
                palette.function
            },
            palette.muted,
        )
    };

    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(8.0), fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(12.5, FontFamily::Proportional),
        text_color,
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

fn draw_science_keypad(ui: &mut Ui, calculator: &mut Calculator, palette: &Palette) {
    let button_width = (LEFT_INNER_WIDTH - 4.0 * SCIENCE_GAP_X) / 5.0;

    for (row_index, row) in SCIENCE_KEY_ROWS.iter().enumerate() {
        if row_index > 0 {
            ui.add_space(SCIENCE_GAP_Y);
        }

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SCIENCE_GAP_X;

            for &(label, action) in row {
                let response = key_button(
                    ui,
                    label,
                    KeyKind::Science,
                    palette,
                    vec2(button_width, SCIENCE_KEY_HEIGHT),
                );
                if !response.clicked() {
                    continue;
                }

                match action {
                    ScienceKey::Function(function) => calculator.function(function),
                    ScienceKey::Square => calculator.square(),
                    ScienceKey::Power => calculator.power(),
                    ScienceKey::Reciprocal => calculator.reciprocal(),
                    ScienceKey::Factorial => calculator.factorial(),
                    ScienceKey::OpenParen => calculator.open_paren(),
                    ScienceKey::CloseParen => calculator.close_paren(),
                    ScienceKey::Pi => calculator.constant(Constant::Pi),
                    ScienceKey::Euler => calculator.constant(Constant::E),
                    ScienceKey::TenPower => calculator.ten_power(),
                }
            }
        });
    }
}

fn draw_display(ui: &mut Ui, calculator: &Calculator, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(LEFT_INNER_WIDTH, DISPLAY_HEIGHT), Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, Rounding::same(18.0), palette.display);
    painter.rect_stroke(
        rect,
        Rounding::same(18.0),
        Stroke::new(1.0_f32, palette.display_border),
    );

    let expression = calculator.expression();
    let primary: String;
    let primary_color: Color32;
    let secondary: Option<(String, Color32)>;

    if let Some(error) = calculator.error() {
        primary = if expression.is_empty() {
            "0".to_owned()
        } else {
            expression.to_owned()
        };
        primary_color = palette.text;
        secondary = Some((error.to_string(), palette.error));
    } else if calculator.just_evaluated() {
        primary = expression.to_owned();
        primary_color = palette.text;
        secondary = calculator
            .last_eval_expression()
            .map(|expression| (format!("{expression} ="), palette.muted));
    } else {
        if expression.is_empty() {
            primary = "0".to_owned();
            primary_color = palette.faint;
        } else {
            primary = expression.to_owned();
            primary_color = palette.text;
        }
        secondary = match calculator.preview() {
            Some(Ok(value)) => Some((format!("= {value}"), palette.operator_text)),
            Some(Err(error)) => Some((error.to_string(), palette.error)),
            None => None,
        };
    }

    let inner = rect.shrink2(vec2(18.0, 14.0));
    let mut secondary_max_width = inner.width();

    // A small "M = …" badge keeps the current memory value visible, similar to
    // the memory indicator in Windows Calculator.
    if let Some(memory) = calculator.memory_text() {
        let max_pill_width = (inner.width() * 0.52).max(60.0);
        let memory_count = calculator.memory_count();
        let text = if memory_count > 1 {
            format!("M ({memory_count}) = {memory}")
        } else {
            format!("M = {memory}")
        };
        let galley = fit_galley(
            painter,
            &text,
            12.0,
            9.5,
            max_pill_width - 12.0,
            palette.operator_text,
        );
        let pill_width = (galley.size().x + 12.0).min(inner.width());
        let pill_rect = Rect::from_min_size(
            pos2(inner.left(), inner.top() + 1.0),
            vec2(pill_width, 20.0),
        );
        painter.rect_filled(pill_rect, Rounding::same(7.0), palette.operator);
        let position = pos2(
            pill_rect.center().x - galley.size().x / 2.0,
            pill_rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(position, galley, palette.operator_text);
        secondary_max_width = (inner.width() - pill_width - 10.0).max(20.0);
    }

    if let Some((text, color)) = secondary {
        let galley = fit_galley(painter, &text, 14.0, 11.0, secondary_max_width, color);
        let position = pos2(
            inner.right() - galley.size().x,
            inner.top() + (22.0 - galley.size().y).max(0.0) / 2.0,
        );
        painter.galley(position, galley, color);
    }

    let primary_area = Rect::from_min_max(
        pos2(inner.left(), inner.top() + 24.0),
        pos2(inner.right(), inner.bottom()),
    );
    let galley = fit_galley(
        painter,
        &primary,
        38.0,
        18.0,
        primary_area.width(),
        primary_color,
    );
    let position = pos2(
        primary_area.right() - galley.size().x,
        primary_area.center().y - galley.size().y / 2.0,
    );
    painter.galley(position, galley, primary_color);
}

fn draw_keypad(ui: &mut Ui, calculator: &mut Calculator, palette: &Palette) {
    let button_width = (LEFT_INNER_WIDTH - 3.0 * KEYPAD_GAP_X) / 4.0;

    for (row_index, row) in KEY_ROWS.iter().enumerate() {
        if row_index > 0 {
            ui.add_space(KEYPAD_GAP_Y);
        }

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = KEYPAD_GAP_X;

            for &(label, kind) in row {
                let response = key_button(ui, label, kind, palette, vec2(button_width, KEY_HEIGHT));
                if !response.clicked() {
                    continue;
                }

                match kind {
                    KeyKind::Digit if label == "," => calculator.decimal(),
                    KeyKind::Digit => {
                        if let Some(digit) = label.chars().next() {
                            calculator.digit(digit);
                        }
                    }
                    KeyKind::Function => match label {
                        "AC" => calculator.clear(),
                        "⌫" => calculator.backspace(),
                        "%" => calculator.percent(),
                        "±" => calculator.toggle_sign(),
                        _ => {}
                    },
                    KeyKind::Operator => {
                        if let Some(operator) = label.chars().next() {
                            calculator.operator(operator);
                        }
                    }
                    KeyKind::Equals => calculator.equals(),
                    KeyKind::Science => {}
                }
            }
        });
    }
}

fn key_button(
    ui: &mut Ui,
    label: &str,
    kind: KeyKind,
    palette: &Palette,
    size: egui::Vec2,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();

    let (base, hover, press, text_color, font_size, corner_radius) = match kind {
        KeyKind::Digit => (
            palette.digit,
            palette.digit_hover,
            palette.digit_press,
            palette.text,
            22.0,
            15.0,
        ),
        KeyKind::Function => (
            palette.function,
            palette.function_hover,
            palette.function_press,
            palette.text,
            19.0,
            15.0,
        ),
        KeyKind::Operator => (
            palette.operator,
            palette.operator_hover,
            palette.operator_press,
            palette.operator_text,
            24.0,
            15.0,
        ),
        KeyKind::Equals => (
            palette.accent,
            palette.accent_hover,
            palette.accent_press,
            palette.on_accent,
            26.0,
            15.0,
        ),
        KeyKind::Science => (
            palette.science,
            palette.science_hover,
            palette.science_press,
            palette.science_text,
            14.5,
            10.0,
        ),
    };

    let fill = if pressed {
        press
    } else if hovered {
        hover
    } else {
        base
    };

    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(corner_radius), fill);
    let label_position = if pressed {
        rect.center() + vec2(0.0, 1.0)
    } else {
        rect.center()
    };

    if label == "⌫" {
        // The default fonts don't contain U+232B, so paint a crisp vector
        // backspace icon instead of relying on a fallback glyph.
        draw_backspace_icon(painter, label_position, text_color);
    } else {
        painter.text(
            label_position,
            Align2::CENTER_CENTER,
            label,
            FontId::new(font_size, FontFamily::Proportional),
            text_color,
        );
    }

    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn draw_backspace_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.9_f32, color);
    painter.add(egui::Shape::closed_line(
        vec![
            pos2(center.x - 11.0, center.y),
            pos2(center.x - 4.0, center.y - 7.0),
            pos2(center.x + 9.0, center.y - 7.0),
            pos2(center.x + 9.0, center.y + 7.0),
            pos2(center.x - 4.0, center.y + 7.0),
        ],
        stroke,
    ));
    painter.line_segment(
        [
            pos2(center.x - 1.0, center.y - 3.2),
            pos2(center.x + 5.0, center.y + 3.2),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(center.x - 1.0, center.y + 3.2),
            pos2(center.x + 5.0, center.y - 3.2),
        ],
        stroke,
    );
}

fn history_card(ui: &mut Ui, calculator: &Calculator, palette: &Palette) -> HistoryAction {
    let mut action = HistoryAction::None;

    ui.allocate_ui_with_layout(
        vec2(RIGHT_CARD_WIDTH, CARD_HEIGHT),
        Layout::top_down(Align::Min),
        |ui| {
            Frame::none()
                .fill(palette.card)
                .stroke(Stroke::new(1.0_f32, palette.card_border))
                .rounding(Rounding::same(24.0))
                .inner_margin(Margin::same(CARD_PADDING))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_min_size(vec2(RIGHT_INNER_WIDTH, CARD_INNER_HEIGHT));

                    let entries = calculator.history();
                    draw_history_title(ui, palette, !entries.is_empty(), &mut action);
                    ui.add_space(HISTORY_GAP);

                    ui.allocate_ui_with_layout(
                        vec2(RIGHT_INNER_WIDTH, HISTORY_LIST_HEIGHT),
                        Layout::top_down(Align::Min),
                        |ui| {
                            if entries.is_empty() {
                                draw_empty_history(ui, palette);
                            } else {
                                ScrollArea::vertical()
                                    .id_salt("history_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 8.0;
                                        for (index, entry) in entries.iter().enumerate() {
                                            if history_item(ui, entry, palette) {
                                                action = HistoryAction::Use(index);
                                            }
                                        }
                                    });
                            }
                        },
                    );

                    ui.add_space(HISTORY_GAP);
                    ui.allocate_ui_with_layout(
                        vec2(RIGHT_INNER_WIDTH, HISTORY_FOOTER_HEIGHT),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Клавиатура: цифры, + − × ÷, ^, ( ), !, Enter, Esc",
                                    )
                                    .size(11.5)
                                    .color(palette.faint),
                                )
                                .selectable(false),
                            );
                        },
                    );
                });
        },
    );

    action
}

fn draw_history_title(
    ui: &mut Ui,
    palette: &Palette,
    has_entries: bool,
    action: &mut HistoryAction,
) {
    ui.allocate_ui_with_layout(
        vec2(RIGHT_INNER_WIDTH, HISTORY_TITLE_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new("История")
                        .size(21.0)
                        .color(palette.text)
                        .strong(),
                )
                .selectable(false),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if history_collapse_button(ui, palette).clicked() {
                    *action = HistoryAction::Toggle;
                }
                let clear_button =
                    egui::Button::new(RichText::new("Очистить").size(13.0).color(palette.muted))
                        .frame(false);
                if ui
                    .add_enabled(has_entries, clear_button)
                    .on_hover_text("Очистить историю")
                    .clicked()
                {
                    *action = HistoryAction::Clear;
                }
            });
        },
    );
}

fn history_collapse_button(ui: &mut Ui, palette: &Palette) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let hovered = response.hovered();

    let painter = ui.painter();
    if hovered {
        painter.rect_filled(rect, Rounding::same(9.0), palette.function_hover);
    }

    let center_x = rect.center().x;
    let center_y = rect.center().y;
    let stroke = Stroke::new(1.7_f32, if hovered { palette.text } else { palette.muted });
    painter.line_segment(
        [
            pos2(center_x - 2.5, center_y - 4.5),
            pos2(center_x + 2.5, center_y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(center_x + 2.5, center_y),
            pos2(center_x - 2.5, center_y + 4.5),
        ],
        stroke,
    );

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Свернуть историю")
}

fn history_item(ui: &mut Ui, entry: &HistoryEntry, palette: &Palette) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, HISTORY_ITEM_HEIGHT), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();

    painter.rect_filled(
        rect,
        Rounding::same(14.0),
        if hovered {
            palette.history_hover
        } else {
            palette.history_item
        },
    );

    let text_right = rect.right() - 14.0;
    let max_width = (rect.width() - 28.0).max(20.0);

    let expression_galley = fit_galley(
        painter,
        &entry.expression,
        13.0,
        10.0,
        max_width,
        palette.muted,
    );
    let expression_position = pos2(
        text_right - expression_galley.size().x,
        rect.top() + 18.0 - expression_galley.size().y / 2.0,
    );
    painter.galley(expression_position, expression_galley, palette.muted);

    let result_galley = fit_galley(painter, &entry.result, 20.0, 13.0, max_width, palette.text);
    let result_position = pos2(
        text_right - result_galley.size().x,
        rect.top() + 42.0 - result_galley.size().y / 2.0,
    );
    painter.galley(result_position, result_galley, palette.text);

    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Подставить результат")
        .clicked()
}

fn draw_empty_history(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), ui.available_height()),
        Sense::hover(),
    );
    let painter = ui.painter();
    let center = rect.center();

    let icon_center = pos2(center.x, center.y - 48.0);
    let icon_rect = Rect::from_center_size(icon_center, vec2(56.0, 56.0));
    painter.rect_filled(icon_rect, Rounding::same(17.0), palette.function);
    for offset in [-6.0, 6.0] {
        painter.rect_filled(
            Rect::from_center_size(pos2(icon_center.x, icon_center.y + offset), vec2(22.0, 3.0)),
            Rounding::same(1.5),
            palette.operator_text,
        );
    }

    painter.text(
        pos2(center.x, center.y + 8.0),
        Align2::CENTER_CENTER,
        "Пока пусто",
        FontId::new(16.0, FontFamily::Proportional),
        palette.text,
    );
    painter.text(
        pos2(center.x, center.y + 33.0),
        Align2::CENTER_CENTER,
        "Выполненные операции",
        FontId::new(12.5, FontFamily::Proportional),
        palette.muted,
    );
    painter.text(
        pos2(center.x, center.y + 51.0),
        Align2::CENTER_CENTER,
        "появятся здесь",
        FontId::new(12.5, FontFamily::Proportional),
        palette.muted,
    );
}

/// Layout `text` on one line, shrinking it to fit `max_width`.
///
/// If it still doesn't fit at `min_size`, the beginning is replaced with an
/// ellipsis. For a calculator this is the useful end to keep: the last digits
/// of a long number are the ones the user is looking at.
fn fit_galley(
    painter: &egui::Painter,
    text: &str,
    base_size: f32,
    min_size: f32,
    max_width: f32,
    color: Color32,
) -> Arc<Galley> {
    let max_width = max_width.max(1.0);
    let mut size = base_size;
    let mut galley = painter.layout_no_wrap(
        text.to_owned(),
        FontId::new(size, FontFamily::Proportional),
        color,
    );

    if galley.size().x > max_width {
        let scale = (max_width / galley.size().x).clamp(0.0, 1.0);
        size = (base_size * scale).max(min_size);
        galley = painter.layout_no_wrap(
            text.to_owned(),
            FontId::new(size, FontFamily::Proportional),
            color,
        );
    }

    while galley.size().x > max_width && size > min_size {
        size = (size - 0.5).max(min_size);
        galley = painter.layout_no_wrap(
            text.to_owned(),
            FontId::new(size, FontFamily::Proportional),
            color,
        );
    }

    if galley.size().x <= max_width {
        return galley;
    }

    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    loop {
        let mut candidate = String::from("…");
        candidate.extend(&chars[chars.len() - keep..]);
        let galley = painter.layout_no_wrap(
            candidate,
            FontId::new(min_size, FontFamily::Proportional),
            color,
        );
        if galley.size().x <= max_width || keep == 0 {
            return galley;
        }
        keep -= 1;
    }
}

/// Generate the window/taskbar icon at runtime so the project does not need a
/// binary `.ico` asset. The orange rounded square with an equals sign matches
/// the logo in the header.
fn app_icon() -> Arc<egui::IconData> {
    const SIZE: u32 = 128;
    const SAMPLES: u32 = 4;
    const ACCENT: [f32; 3] = [255.0, 159.0, 10.0];
    const MARK: [f32; 3] = [26.0, 18.0, 5.0];

    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);

    for pixel_y in 0..SIZE {
        for pixel_x in 0..SIZE {
            let mut background = 0u32;
            let mut bars = 0u32;

            for sample_y in 0..SAMPLES {
                for sample_x in 0..SAMPLES {
                    let x = (pixel_x as f32 + (sample_x as f32 + 0.5) / SAMPLES as f32) / 2.0;
                    let y = (pixel_y as f32 + (sample_y as f32 + 0.5) / SAMPLES as f32) / 2.0;

                    let in_background = inside_rounded_rect(x, y, 0.0, 0.0, 64.0, 64.0, 17.0);
                    let in_bars = in_background
                        && (inside_rounded_rect(x, y, 18.0, 22.0, 46.0, 28.0, 3.0)
                            || inside_rounded_rect(x, y, 18.0, 36.0, 46.0, 42.0, 3.0));

                    if in_background {
                        background += 1;
                    }
                    if in_bars {
                        bars += 1;
                    }
                }
            }

            if background == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            let total = (SAMPLES * SAMPLES) as f32;
            let alpha = (background as f32 / total * 255.0).round() as u8;
            let mark_share = bars as f32 / background as f32;
            let color = std::array::from_fn::<u8, 3, _>(|channel| {
                (ACCENT[channel] + (MARK[channel] - ACCENT[channel]) * mark_share).round() as u8
            });
            rgba.extend_from_slice(&[color[0], color[1], color[2], alpha]);
        }
    }

    Arc::new(egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    })
}

fn inside_rounded_rect(
    x: f32,
    y: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
) -> bool {
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    let closest_x = x.clamp(left + radius, right - radius);
    let closest_y = y.clamp(top + radius, bottom - radius);
    let dx = x - closest_x;
    let dy = y - closest_y;
    dx * dx + dy * dy <= radius * radius
}

/// Native viewport options shared by `main`.
pub fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([WINDOW_WIDTH_CLOSED, WINDOW_HEIGHT])
            .with_min_inner_size([WINDOW_WIDTH_CLOSED, WINDOW_HEIGHT])
            .with_max_inner_size([WINDOW_WIDTH_OPEN, WINDOW_HEIGHT])
            .with_resizable(false)
            .with_title("Калькулятор")
            .with_icon(app_icon()),
        centered: true,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Key, Modifiers};

    fn key_event(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn memory_shortcuts_match_windows_calculator() {
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let actions = keyboard_actions(&[
            key_event(Key::M, ctrl),
            key_event(Key::R, ctrl),
            key_event(Key::P, ctrl),
            key_event(Key::Q, ctrl),
            key_event(Key::L, ctrl),
        ]);
        assert_eq!(
            actions,
            vec![
                KeyAction::MemoryStore,
                KeyAction::MemoryRecall,
                KeyAction::MemoryAdd,
                KeyAction::MemorySubtract,
                KeyAction::MemoryClear,
            ]
        );
    }

    #[test]
    fn memory_shortcuts_need_ctrl_and_ignore_key_repeats() {
        assert!(keyboard_actions(&[key_event(Key::M, Modifiers::default())]).is_empty());

        let repeated = Event::Key {
            key: Key::M,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: Modifiers {
                ctrl: true,
                ..Default::default()
            },
        };
        assert!(keyboard_actions(&[repeated]).is_empty());
    }

    #[test]
    fn regular_text_still_becomes_calculator_input() {
        let actions = keyboard_actions(&[Event::Text("7+(2,5^3)!".to_owned())]);
        assert_eq!(
            actions,
            vec![
                KeyAction::Digit('7'),
                KeyAction::Operator('+'),
                KeyAction::OpenParen,
                KeyAction::Digit('2'),
                KeyAction::Decimal,
                KeyAction::Digit('5'),
                KeyAction::Operator('^'),
                KeyAction::Digit('3'),
                KeyAction::CloseParen,
                KeyAction::Factorial,
            ]
        );
    }

    #[test]
    fn memory_count_label_uses_russian_plural_forms() {
        assert_eq!(memory_count_label(0), "0 значений");
        assert_eq!(memory_count_label(1), "1 значение");
        assert_eq!(memory_count_label(2), "2 значения");
        assert_eq!(memory_count_label(5), "5 значений");
        assert_eq!(memory_count_label(11), "11 значений");
        assert_eq!(memory_count_label(21), "21 значение");
    }
}
