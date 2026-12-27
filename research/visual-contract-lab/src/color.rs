/// <summary>以八位元通道保存不透明或半透明 sRGB 顏色。</summary>
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl Color {
    /// <summary>建立不透明的 sRGB 顏色。</summary>
    pub const fn srgb(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: u8::MAX,
        }
    }

    /// <summary>以指定的零至二百五十五透明度建立顏色。</summary>
    pub const fn with_alpha(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// <summary>依明確的 sRGB 通道模型合成到不透明背景，回傳合成後的不透明色。</summary>
    pub fn composite_over(self, background: Color) -> Option<Color> {
        if background.alpha != u8::MAX {
            return None;
        }

        // 只在合成結束時四捨五入，避免多層透明度提前量化。
        let inverse_alpha = u16::from(u8::MAX - self.alpha);
        let composite_channel = |foreground: u8, backdrop: u8| -> u8 {
            let numerator = u16::from(foreground) * u16::from(self.alpha)
                + u16::from(backdrop) * inverse_alpha
                + 127;
            (numerator / 255) as u8
        };

        Some(Color::srgb(
            composite_channel(self.red, background.red),
            composite_channel(self.green, background.green),
            composite_channel(self.blue, background.blue),
        ))
    }

    /// <summary>計算不透明顏色在 sRGB 轉移函數下的相對亮度。</summary>
    pub fn relative_luminance(self) -> Option<f32> {
        if self.alpha != u8::MAX {
            return None;
        }

        let linear_channel = |value: u8| -> f32 {
            let normalized = f32::from(value) / 255.0;
            if normalized <= 0.03928 {
                normalized / 12.92
            } else {
                ((normalized + 0.055) / 1.055).powf(2.4)
            }
        };

        Some(
            0.2126 * linear_channel(self.red)
                + 0.7152 * linear_channel(self.green)
                + 0.0722 * linear_channel(self.blue),
        )
    }

    /// <summary>回傳兩個不透明顏色的對比比值，任一顏色透明時回傳無結果。</summary>
    pub fn contrast_ratio(self, other: Color) -> Option<f32> {
        let first = self.relative_luminance()?;
        let second = other.relative_luminance()?;
        Some((first.max(second) + 0.05) / (first.min(second) + 0.05))
    }
}
