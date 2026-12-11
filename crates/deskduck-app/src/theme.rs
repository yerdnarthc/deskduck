//! Gruvbox Dark theme, `#FAAC43` amber accent, bundled `Jost` & `Iosevka`
//! typography, spacing tokens, and stateful widget style functions.

use iced::border::Radius;
use iced::theme::Palette;
use iced::widget::{
    button, checkbox, container, radio, rule, scrollable, slider, text, text_input, toggler,
};
use iced::{Background, Border, Color, Font, Shadow, Theme, font};

/// Embedded `Jost` Medium font bytes (UI/labels — 500 weight for crisp grayscale AA).
pub(crate) const JOST_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Jost-Medium.ttf");
/// Embedded `Jost` Bold font bytes (headers/emphasis).
pub(crate) const JOST_BOLD: &[u8] = include_bytes!("../assets/fonts/Jost-Bold.ttf");
/// Embedded `Iosevka Extended` Regular font bytes (numeric readouts/metrics).
pub(crate) const IOSEVKA_REGULAR: &[u8] = include_bytes!("../assets/fonts/Iosevka-Regular.ttf");
/// Embedded `Iosevka Extended` Bold font bytes (prominent numeric readouts).
pub(crate) const IOSEVKA_BOLD: &[u8] = include_bytes!("../assets/fonts/Iosevka-Bold.ttf");

/// Primary UI font (`Jost` Medium 500).
pub(crate) const FONT_UI: Font = Font {
    weight: font::Weight::Medium,
    ..Font::with_name("Jost")
};
/// Bold UI font (`Jost` Bold 700).
pub(crate) const FONT_UI_BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..Font::with_name("Jost")
};
/// Monospace numeric readout font (`Iosevka Extended`).
pub(crate) const FONT_MONO: Font = Font {
    stretch: font::Stretch::Expanded,
    ..Font::with_name("Iosevka")
};
/// Bold monospace numeric readout font (`Iosevka Extended` Bold).
pub(crate) const FONT_MONO_BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..FONT_MONO
};

// Spacing scale tokens
pub(crate) const SP_1: f32 = 4.0;
pub(crate) const SP_2: f32 = 8.0;
pub(crate) const SP_3: f32 = 12.0;
pub(crate) const SP_4: f32 = 16.0;

// Typography scale tokens (+1px on small sizes for Jost's lower x-height under grayscale AA)
pub(crate) const TEXT_XS: f32 = 13.0;
pub(crate) const TEXT_SM: f32 = 14.0;
pub(crate) const TEXT_BASE: f32 = 15.0;
pub(crate) const TEXT_XL: f32 = 22.0;
pub(crate) const TEXT_TITLE: f32 = 26.0;

// Gruvbox Dark palette + #FAAC43 amber accent
pub(crate) const BG_HARD: Color = iced::color!(0x001D_2021);
pub(crate) const BG_BASE: Color = iced::color!(0x0028_2828);
pub(crate) const SURFACE: Color = iced::color!(0x003C_3836);
pub(crate) const SURFACE_RAISED: Color = iced::color!(0x0050_4945);
pub(crate) const BORDER_COLOR: Color = iced::color!(0x0066_5C54);
pub(crate) const TEXT_PRIMARY: Color = iced::color!(0x00EB_DBB2);
pub(crate) const TEXT_MUTED: Color = iced::color!(0x00A8_9984);
pub(crate) const TEXT_FAINT: Color = iced::color!(0x0092_8374);
pub(crate) const ACCENT: Color = iced::color!(0x00FA_AC43);
pub(crate) const ACCENT_HOVER: Color = iced::color!(0x00FA_BD2F);
pub(crate) const ACCENT_PRESSED: Color = iced::color!(0x00D7_9921);
pub(crate) const ACCENT_SOFT: Color = iced::color!(0x00FA_AC43, 0.18);
pub(crate) const ACCENT_SOFT_BORDER: Color = iced::color!(0x00FA_AC43, 0.35);
pub(crate) const DANGER: Color = iced::color!(0x00FB_4934);
pub(crate) const SUCCESS: Color = iced::color!(0x00B8_BB26);

/// Whether a tab button represents the currently active tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabHighlight {
    Active,
    Inactive,
}

/// Whether a session row is currently causing the target to duck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionRowHighlight {
    Normal,
    CausingDuck,
}

/// Visual tone for the Status Hero indicator dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusDotTone {
    /// Ducking / Ducked / Holding / Releasing — amber accent.
    Active,
    /// Normal idle — primary cream text color.
    Normal,
    /// Disabled — muted border tone.
    Disabled,
}

/// Builds the custom `DeskDuck` Gruvbox Dark `iced::Theme`.
pub(crate) fn gruvbox_theme() -> Theme {
    Theme::custom(
        "DeskDuck Gruvbox Dark".to_owned(),
        Palette {
            background: BG_BASE,
            text: TEXT_PRIMARY,
            primary: ACCENT,
            success: SUCCESS,
            warning: ACCENT,
            danger: DANGER,
        },
    )
}

pub(crate) fn header_bar_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_HARD)),
        border: Border {
            color: SURFACE,
            width: 1.0,
            radius: Radius::new(0.0),
        },
        ..container::Style::default()
    }
}

pub(crate) fn hero_container(_theme: &Theme) -> container::Style {
    // Keep Shadow::default() (transparent): iced_tiny_skia 0.14.1 draws shadows
    // without a clip_mask, causing unclipped darkening on scroll and partial repaints.
    container::Style {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: BORDER_COLOR,
            width: 1.0,
            radius: Radius::new(8.0),
        },
        ..container::Style::default()
    }
}

pub(crate) fn card_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: SURFACE_RAISED,
            width: 1.0,
            radius: Radius::new(8.0),
        },
        ..container::Style::default()
    }
}

pub(crate) fn list_box_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_HARD)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::new(6.0),
        },
        ..container::Style::default()
    }
}

pub(crate) fn table_header_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(SURFACE)),
        border: Border {
            color: SURFACE_RAISED,
            width: 1.0,
            radius: Radius::new(6.0),
        },
        ..container::Style::default()
    }
}

pub(crate) fn session_row_container(
    highlight: SessionRowHighlight,
) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| match highlight {
        SessionRowHighlight::CausingDuck => container::Style {
            background: Some(Background::Color(ACCENT_SOFT)),
            border: Border {
                color: ACCENT_SOFT_BORDER,
                width: 1.0,
                radius: Radius::new(4.0),
            },
            ..container::Style::default()
        },
        SessionRowHighlight::Normal => container::Style {
            background: None,
            border: Border {
                color: Color::TRANSPARENT,
                width: 1.0,
                radius: Radius::new(4.0),
            },
            ..container::Style::default()
        },
    }
}

pub(crate) fn rule_style(_theme: &Theme) -> rule::Style {
    rule::Style {
        color: SURFACE_RAISED,
        radius: Radius::new(0.0),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub(crate) fn status_dot_style(tone: StatusDotTone) -> impl Fn(&Theme) -> container::Style {
    let color = match tone {
        StatusDotTone::Active => ACCENT,
        StatusDotTone::Normal => TEXT_PRIMARY,
        StatusDotTone::Disabled => BORDER_COLOR,
    };
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(color)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::new(999.0),
        },
        ..container::Style::default()
    }
}

pub(crate) fn muted_text(_theme: &Theme) -> text::Style {
    text::Style {
        color: Some(TEXT_MUTED),
    }
}

pub(crate) fn accent_text(_theme: &Theme) -> text::Style {
    text::Style {
        color: Some(ACCENT),
    }
}

pub(crate) fn success_text(_theme: &Theme) -> text::Style {
    text::Style {
        color: Some(SUCCESS),
    }
}

pub(crate) fn faint_text(_theme: &Theme) -> text::Style {
    text::Style {
        color: Some(TEXT_FAINT),
    }
}

pub(crate) fn section_header_text(_theme: &Theme) -> text::Style {
    text::Style {
        color: Some(TEXT_MUTED),
    }
}

pub(crate) fn tab_button(
    highlight: TabHighlight,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let (bg, text_color, border_color) = match (highlight, status) {
            (TabHighlight::Active, button::Status::Pressed) => {
                (ACCENT_PRESSED, BG_HARD, ACCENT_PRESSED)
            }
            (TabHighlight::Active, button::Status::Hovered) => {
                (ACCENT_HOVER, BG_HARD, ACCENT_HOVER)
            }
            (TabHighlight::Active, button::Status::Disabled) => {
                (SURFACE_RAISED, TEXT_FAINT, BORDER_COLOR)
            }
            (TabHighlight::Active, button::Status::Active) => (ACCENT, BG_HARD, ACCENT),
            (TabHighlight::Inactive, button::Status::Hovered) => {
                (SURFACE_RAISED, TEXT_PRIMARY, BORDER_COLOR)
            }
            (TabHighlight::Inactive, button::Status::Pressed) => {
                (SURFACE, TEXT_PRIMARY, BORDER_COLOR)
            }
            (TabHighlight::Inactive, button::Status::Disabled) => (BG_HARD, TEXT_FAINT, SURFACE),
            (TabHighlight::Inactive, button::Status::Active) => {
                (SURFACE, TEXT_MUTED, SURFACE_RAISED)
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::new(6.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub(crate) fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_color, border_color) = match status {
        button::Status::Active => (ACCENT, BG_HARD, ACCENT),
        button::Status::Hovered => (ACCENT_HOVER, BG_HARD, ACCENT_HOVER),
        button::Status::Pressed => (ACCENT_PRESSED, BG_HARD, ACCENT_PRESSED),
        button::Status::Disabled => (SURFACE_RAISED, TEXT_FAINT, BORDER_COLOR),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::new(6.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub(crate) fn secondary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_color, border_color) = match status {
        button::Status::Active => (SURFACE_RAISED, TEXT_PRIMARY, BORDER_COLOR),
        button::Status::Hovered => (BORDER_COLOR, TEXT_PRIMARY, ACCENT),
        button::Status::Pressed => (SURFACE, TEXT_PRIMARY, BORDER_COLOR),
        button::Status::Disabled => (SURFACE, TEXT_FAINT, SURFACE_RAISED),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::new(6.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub(crate) fn dropdown_row_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, text_color) = match status {
        button::Status::Active => (Color::TRANSPARENT, TEXT_PRIMARY),
        button::Status::Hovered => (SURFACE_RAISED, TEXT_PRIMARY),
        button::Status::Pressed => (BORDER_COLOR, TEXT_PRIMARY),
        button::Status::Disabled => (Color::TRANSPARENT, TEXT_FAINT),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::new(4.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub(crate) fn power_toggler(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let (background, foreground, border_color) = match status {
        toggler::Status::Active { is_toggled: true } => (ACCENT, BG_HARD, ACCENT),
        toggler::Status::Hovered { is_toggled: true } => (ACCENT_HOVER, BG_HARD, ACCENT_HOVER),
        toggler::Status::Active { is_toggled: false } => (BG_HARD, TEXT_MUTED, BORDER_COLOR),
        toggler::Status::Hovered { is_toggled: false } => (SURFACE_RAISED, TEXT_PRIMARY, ACCENT),
        toggler::Status::Disabled { is_toggled: true } => {
            (SURFACE_RAISED, TEXT_FAINT, BORDER_COLOR)
        }
        toggler::Status::Disabled { is_toggled: false } => (BG_HARD, TEXT_FAINT, SURFACE_RAISED),
    };
    toggler::Style {
        background: Background::Color(background),
        background_border_width: 1.0,
        background_border_color: border_color,
        foreground: Background::Color(foreground),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        border_radius: Some(Radius::new(999.0)),
        padding_ratio: 0.12,
        text_color: Some(TEXT_PRIMARY),
    }
}

pub(crate) fn app_text_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let (bg, border_color, value) = match status {
        text_input::Status::Active => (BG_HARD, BORDER_COLOR, TEXT_PRIMARY),
        text_input::Status::Hovered => (BG_HARD, TEXT_MUTED, TEXT_PRIMARY),
        text_input::Status::Focused { .. } => (BG_HARD, ACCENT, TEXT_PRIMARY),
        text_input::Status::Disabled => (SURFACE, SURFACE_RAISED, TEXT_FAINT),
    };
    text_input::Style {
        background: Background::Color(bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::new(6.0),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_FAINT,
        value,
        selection: iced::color!(0x00FA_AC43, 0.35),
    }
}

pub(crate) fn app_checkbox(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let (bg, icon_color, border_color, text_color) = match status {
        checkbox::Status::Active { is_checked: true } => (ACCENT, BG_HARD, ACCENT, TEXT_PRIMARY),
        checkbox::Status::Hovered { is_checked: true } => {
            (ACCENT_HOVER, BG_HARD, ACCENT_HOVER, TEXT_PRIMARY)
        }
        checkbox::Status::Active { is_checked: false } => {
            (BG_BASE, TEXT_PRIMARY, BORDER_COLOR, TEXT_PRIMARY)
        }
        checkbox::Status::Hovered { is_checked: false } => {
            (SURFACE_RAISED, TEXT_PRIMARY, ACCENT, TEXT_PRIMARY)
        }
        checkbox::Status::Disabled { is_checked: true } => {
            (SURFACE_RAISED, TEXT_FAINT, BORDER_COLOR, TEXT_FAINT)
        }
        checkbox::Status::Disabled { is_checked: false } => {
            (BG_BASE, TEXT_FAINT, SURFACE_RAISED, TEXT_FAINT)
        }
    };
    checkbox::Style {
        background: Background::Color(bg),
        icon_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::new(4.0),
        },
        text_color: Some(text_color),
    }
}

pub(crate) fn app_radio(_theme: &Theme, status: radio::Status) -> radio::Style {
    let (bg, dot_color, border_color) = match status {
        radio::Status::Active { is_selected: true } => (BG_HARD, ACCENT, ACCENT),
        radio::Status::Hovered { is_selected: true } => {
            (SURFACE_RAISED, ACCENT_HOVER, ACCENT_HOVER)
        }
        radio::Status::Active { is_selected: false } => (BG_HARD, Color::TRANSPARENT, BORDER_COLOR),
        radio::Status::Hovered { is_selected: false } => (SURFACE_RAISED, TEXT_FAINT, ACCENT),
    };
    radio::Style {
        background: Background::Color(bg),
        dot_color,
        border_width: 1.5,
        border_color,
        text_color: Some(TEXT_PRIMARY),
    }
}

pub(crate) fn app_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let (fill_color, handle_bg, handle_border) = match status {
        slider::Status::Active => (ACCENT, TEXT_PRIMARY, ACCENT),
        slider::Status::Hovered => (ACCENT_HOVER, TEXT_PRIMARY, ACCENT_HOVER),
        slider::Status::Dragged => (ACCENT_PRESSED, ACCENT, TEXT_PRIMARY),
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(fill_color),
                Background::Color(SURFACE_RAISED),
            ),
            width: 4.0,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::new(2.0),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 7.5 },
            background: Background::Color(handle_bg),
            border_width: 2.0,
            border_color: handle_border,
        },
    }
}

pub(crate) fn app_scrollable(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Active { .. } => SURFACE_RAISED,
        scrollable::Status::Hovered { .. } => BORDER_COLOR,
        scrollable::Status::Dragged { .. } => ACCENT,
    };
    let rail = scrollable::Rail {
        background: Some(Background::Color(BG_HARD)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::new(4.0),
        },
        scroller: scrollable::Scroller {
            background: Background::Color(scroller_color),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::new(4.0),
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(SURFACE),
            border: Border {
                color: BORDER_COLOR,
                width: 1.0,
                radius: Radius::new(4.0),
            },
            shadow: Shadow::default(),
            icon: theme.extended_palette().background.base.text,
        },
    }
}

#[cfg(test)]
mod tests {
    use iced::widget::{button, scrollable};

    use super::{
        SessionRowHighlight, StatusDotTone, TabHighlight, app_scrollable, card_container,
        dropdown_row_button, gruvbox_theme, header_bar_container, hero_container,
        list_box_container, primary_button, secondary_button, session_row_container,
        status_dot_style, tab_button, table_header_container,
    };

    #[test]
    fn all_styles_keep_transparent_shadows() {
        let theme = gruvbox_theme();
        let assert_no_shadow = |name: &str, alpha: f32| {
            assert!(
                alpha == 0.0,
                "{name} must keep a transparent shadow under iced_tiny_skia 0.14.1 (got alpha={alpha})"
            );
        };

        assert_no_shadow(
            "header_bar_container",
            header_bar_container(&theme).shadow.color.a,
        );
        assert_no_shadow("hero_container", hero_container(&theme).shadow.color.a);
        assert_no_shadow("card_container", card_container(&theme).shadow.color.a);
        assert_no_shadow(
            "list_box_container",
            list_box_container(&theme).shadow.color.a,
        );
        assert_no_shadow(
            "table_header_container",
            table_header_container(&theme).shadow.color.a,
        );
        for highlight in [
            SessionRowHighlight::Normal,
            SessionRowHighlight::CausingDuck,
        ] {
            assert_no_shadow(
                "session_row_container",
                session_row_container(highlight)(&theme).shadow.color.a,
            );
        }

        for tone in [
            StatusDotTone::Active,
            StatusDotTone::Normal,
            StatusDotTone::Disabled,
        ] {
            assert_no_shadow(
                "status_dot_style",
                status_dot_style(tone)(&theme).shadow.color.a,
            );
        }

        let btn_statuses = [
            button::Status::Active,
            button::Status::Hovered,
            button::Status::Pressed,
            button::Status::Disabled,
        ];
        for status in btn_statuses {
            assert_no_shadow(
                "primary_button",
                primary_button(&theme, status).shadow.color.a,
            );
            assert_no_shadow(
                "secondary_button",
                secondary_button(&theme, status).shadow.color.a,
            );
            assert_no_shadow(
                "dropdown_row_button",
                dropdown_row_button(&theme, status).shadow.color.a,
            );
            for highlight in [TabHighlight::Active, TabHighlight::Inactive] {
                assert_no_shadow(
                    "tab_button",
                    tab_button(highlight)(&theme, status).shadow.color.a,
                );
            }
        }

        let scroll_status = scrollable::Status::Active {
            is_horizontal_scrollbar_disabled: false,
            is_vertical_scrollbar_disabled: false,
        };
        assert_no_shadow(
            "app_scrollable",
            app_scrollable(&theme, scroll_status)
                .auto_scroll
                .shadow
                .color
                .a,
        );
    }
}
