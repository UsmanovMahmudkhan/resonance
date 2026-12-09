use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Document, Element, Event, EventTarget, HtmlInputElement, HtmlSelectElement, Window};

pub fn window() -> Window {
    web_sys::window().expect("studio runs in a browser window")
}

pub fn document() -> Document {
    window().document().expect("browser document")
}

pub fn element(id: &str) -> Element {
    document()
        .get_element_by_id(id)
        .unwrap_or_else(|| panic!("missing studio element: {id}"))
}

pub fn input(id: &str) -> HtmlInputElement {
    element(id).unchecked_into()
}

pub fn select(id: &str) -> HtmlSelectElement {
    element(id).unchecked_into()
}

pub fn text(id: &str, value: &str) {
    element(id).set_text_content(Some(value));
}

pub fn listen<T: JsCast + 'static>(
    target: &EventTarget,
    kind: &str,
    mut handler: impl FnMut(T) + 'static,
) {
    let callback = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
        if let Ok(event) = event.dyn_into() {
            handler(event);
        }
    });
    target
        .add_event_listener_with_callback(kind, callback.as_ref().unchecked_ref())
        .expect("add event listener");
    callback.forget();
}

pub fn click(id: &str, mut handler: impl FnMut() + 'static) {
    listen::<Event>(&element(id), "click", move |_| handler());
}
