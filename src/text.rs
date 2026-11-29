use pumpkin_plugin_api_v0_2::{TextComponent, common::NamedColor};

pub fn prefix() -> TextComponent {
    TextComponent::text("[")
        .color_named(NamedColor::DarkGray)
        .add_child(
            TextComponent::text("Trollify")
                .color_named(NamedColor::Gold)
                .bold(true),
        )
        .add_child(TextComponent::text("] ").color_named(NamedColor::DarkGray))
}

pub fn info(msg: &str) -> TextComponent {
    prefix().add_child(TextComponent::text(msg).color_named(NamedColor::Gray))
}

pub fn success(msg: &str) -> TextComponent {
    prefix().add_child(TextComponent::text(msg).color_named(NamedColor::Green))
}

pub fn error(msg: &str) -> TextComponent {
    prefix().add_child(TextComponent::text(msg).color_named(NamedColor::Red))
}

pub fn accent(label: &str, value: &str) -> TextComponent {
    TextComponent::text(label)
        .color_named(NamedColor::Gray)
        .add_child(TextComponent::text(value).color_named(NamedColor::Yellow))
}