-- Register the real DEVdots rules against a stub of the Hyprland Lua API.
package.path = "hypr/?.lua;" .. package.path

local rules = {}
hl = {
    window_rule = function(rule)
        rules[rule.name] = rule
    end,
}

local preference
package.loaded.settings = function(key, default)
    assert(key == "POPUP_ANIMATION")
    return preference or default
end

for _, enabled in ipairs({ true, false }) do
    preference = not enabled and "0" or nil
    dofile("hypr/rules.lua")

    local animation = assert(rules["devdots-popup-animation"])
    assert(animation.animation == "gnomed")
    assert(animation.no_anim == not enabled)
    for _, vertical in ipairs({ "top", "bottom" }) do
        for _, side in ipairs({ "left", "right" }) do
            local corner = vertical .. "-" .. side
            for _, group in ipairs({ "quickshelf-notification-popup-", "quickshelf-stt-" }) do
                local popup = assert(rules[group .. corner])
                assert(popup.float and popup.pin and popup.no_initial_focus)
                assert(popup.animation == nil and popup.no_anim == nil)
            end
        end
    end
    assert(rules["quickshelf-notification-drawer"].animation == nil)
end
