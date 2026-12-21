local setting = require("settings")
hl.config({
    input = {
        kb_layout           = setting("KEYBOARD_LAYOUT", "us"),
        kb_variant          = "",
        kb_model            = "",
        kb_options          = "",
        kb_rules            = "",
        follow_mouse        = 1,
        mouse_refocus       = false,
        sensitivity         = 0,
        touchpad = {
            natural_scroll       = setting("NATURAL_SCROLL", "0") == "1",
            disable_while_typing = true,
            scroll_factor        = 1.0,
            clickfinger_behavior = true,
        },
    },
})
