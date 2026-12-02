pub struct Layer {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
    visible: bool,
    opacity: f32,
    name: String,
}

impl Layer {
    pub fn new(width: i32, height: i32, name: String) -> Self {
        let len = (width.max(0) as usize).saturating_mul(height.max(0) as usize);
        Self {
            width,
            height,
            pixels: vec![0x0000_0000; len],
            visible: true,
            opacity: 1.0,
            name,
        }
    }

    pub fn from_parts(
        width: i32,
        height: i32,
        name: String,
        visible: bool,
        opacity: f32,
        pixels: Vec<u32>,
    ) -> Self {
        Self {
            width,
            height,
            pixels,
            visible,
            opacity: opacity.clamp(0.0, 1.0),
            name,
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, color_argb: u32) {
        if x >= 0 && x < self.width && y >= 0 && y < self.height {
            let idx = (y as usize) * (self.width as usize) + (x as usize);
            if let Some(slot) = self.pixels.get_mut(idx) {
                *slot = color_argb;
            }
        }
    }

    #[inline]
    pub fn get_pixel(&self, x: i32, y: i32) -> u32 {
        if x >= 0 && x < self.width && y >= 0 && y < self.height {
            let idx = (y as usize) * (self.width as usize) + (x as usize);
            return self.pixels.get(idx).copied().unwrap_or(0);
        }
        0
    }

    #[inline]
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    #[inline]
    pub fn set_visible(&mut self, v: bool) {
        self.visible = v;
    }

    #[inline]
    pub fn get_opacity(&self) -> f32 {
        self.opacity
    }

    #[inline]
    pub fn set_opacity(&mut self, o: f32) {
        self.opacity = o.clamp(0.0, 1.0);
    }

    #[inline]
    pub fn get_name(&self) -> &str {
        &self.name
    }

    #[inline]
    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    #[inline]
    pub fn width(&self) -> i32 {
        self.width
    }

    #[inline]
    pub fn height(&self) -> i32 {
        self.height
    }

    #[inline]
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    #[inline]
    pub fn pixels_mut(&mut self) -> &mut [u32] {
        &mut self.pixels
    }
}
