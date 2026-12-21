use crate::view::pressed;
use js_sys::Reflect;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AudioContext, AudioContextState, HtmlElement, Window};

#[derive(Default)]
pub struct Sound(Rc<RefCell<Option<AudioContext>>>);

impl Sound {
    pub fn supported(window: &Window) -> bool {
        Reflect::get(window, &"AudioContext".into()).is_ok_and(|v| v.is_function())
    }

    pub fn toggle(&self, button: HtmlElement) {
        let _ = button.set_attribute("disabled", "");
        // Construct and resume in this click's activation, before yielding.
        let previous = self.0.take();
        let operation = match previous {
            Some(ctx) => ctx.close().map(|promise| (promise, None)),
            None => {
                AudioContext::new().and_then(|ctx| ctx.resume().map(|promise| (promise, Some(ctx))))
            }
        };
        let slot = self.0.clone();
        spawn_local(async move {
            if let Ok((promise, next)) = operation
                && JsFuture::from(promise).await.is_ok()
            {
                slot.replace(next);
            }
            let enabled = slot.borrow().is_some();
            pressed(&button, enabled);
            button.set_title(if enabled {
                "Turn countdown sound off"
            } else {
                "Turn countdown sound on"
            });
            let _ = button.remove_attribute("disabled");
        });
    }

    pub fn chime(&self) -> Result<(), JsValue> {
        let context = self.0.borrow();
        let Some(ctx) = context
            .as_ref()
            .filter(|ctx| ctx.state() == AudioContextState::Running)
        else {
            return Ok(());
        };
        let start = ctx.current_time();
        for (pitch, delay) in [(660.0, 0.0), (880.0, 0.19)] {
            let at = start + delay;
            let note = ctx.create_oscillator()?;
            let volume = ctx.create_gain()?;
            note.frequency().set_value(pitch);
            let gain = volume.gain();
            gain.set_value_at_time(0.0001, at)?;
            gain.exponential_ramp_to_value_at_time(0.09, at + 0.025)?;
            gain.exponential_ramp_to_value_at_time(0.0001, at + 0.65)?;
            note.connect_with_audio_node(&volume)?;
            volume.connect_with_audio_node(&ctx.destination())?;
            note.start_with_when(at)?;
            note.stop_with_when(at + 0.67)?;
            let ended = Closure::<dyn FnMut()>::once(move || {
                let _ = volume.disconnect();
            });
            note.set_onended(Some(ended.into_js_value().unchecked_ref()));
        }
        Ok(())
    }
}
