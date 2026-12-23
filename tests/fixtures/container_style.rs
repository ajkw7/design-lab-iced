// The emboss (0.70) is left out: an iced container has only one shadow.
iced::widget::container::Style {
    text_color: Some(iced::Color::from_rgba(0.078, 0.082, 0.102, 1.00)),
    background: Some(iced::Background::Color(iced::Color::from_rgba(0.977, 0.677, 0.730, 0.50))),
    border: iced::Border {
        color: iced::Color::from_rgba(1.000, 1.000, 1.000, 0.55),
        width: 2.0,
        radius: iced::border::radius(36.0),
    },
    shadow: iced::Shadow {
        color: iced::Color::from_rgba(0.690, 0.353, 0.541, 0.45),
        offset: iced::Vector::new(6.0, 6.0),
        blur_radius: 22.0,
    },
    ..iced::widget::container::Style::default()
}
