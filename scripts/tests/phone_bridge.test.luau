--!strict
local T = require("vise_test")

T.test("asks the native plugin and does not register in direct mode", function()
    T.wait(100)
    T.equal(#T.events("pandamart:phone:ask") > 0, true)
    T.clear_events()
    vise.events.emit("pandamart:phone:mode", { folder = false })
    T.wait(2300)
    T.equal(#T.events("pandamart:phone:ask"), 0)
    T.equal(#T.events("pandamart:phone:mart:ready"), 0)
    T.equal(#T.events("pandamart:phone:kea:ready"), 0)
end)

T.test("disabled furniture does not register or open Pandakea", function()
    T.clear_events()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true, furniture = false, tabs = 15 })
    vise.events.emit("pandamart:phone:shell:open", { app = "kea" })
    T.wait(100)
    T.equal(#T.events("pandamart:phone:kea:ready"), 0)
    local shell = T.events("pandamart:phone:shell")
    T.equal(shell[#shell].payload.action, "ready")
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    T.wait(100)
    shell = T.events("pandamart:phone:shell")
    T.equal(shell[#shell].payload.action, "open")
    T.press("BACKSPACE")
    T.wait(100)
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true, furniture = true, tabs = 15 })
end)

T.test("disabled feature tabs are omitted from the shell fallback", function()
    T.reset()
    T.clear_events()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true, furniture = true, tabs = 6 })
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    T.wait(100)
    local function selected(): string
        local events = T.events("pandamart:phone:shell")
        return events[#events].payload.selected
    end
    T.equal(selected(), "Properties")
    T.press("DOWN")
    T.wait(100)
    T.equal(selected(), "Services")
    T.press("DOWN")
    T.wait(100)
    T.equal(selected(), "Properties")
    T.press("BACKSPACE")
    T.wait(100)
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true, furniture = true, tabs = 15 })
end)

T.test("the VISE shell opens both apps, navigates and returns without using the legacy launch", function()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    local function state(action: string, screen: string, selected: string)
        local events = T.events("pandamart:phone:shell")
        local last = events[#events]
        T.equal(last.payload.action, action)
        T.equal(last.payload.screen, screen)
        T.equal(last.payload.selected, selected)
    end
    T.wait(100)
    state("open", "home", "Vehicles")
    T.press("DOWN")
    T.wait(100)
    state("move", "home", "Properties")
    T.press("ENTER")
    T.wait(100)
    state("select", "detail", "Properties")
    T.press("BACKSPACE")
    T.wait(100)
    state("back", "home", "Properties")
    T.press("BACKSPACE")
    T.wait(100)
    state("close", "home", "Properties")
    vise.events.emit("pandamart:phone:shell:open", { app = "kea" })
    state("open", "home", "Living room")
    T.press("UP")
    T.wait(100)
    state("move", "home", "Storage")
    T.pad_press("B")
    T.wait(100)
    state("close", "home", "Storage")
    T.equal(#T.events("pandamart:phone:mart:open"), 0)
    T.equal(#T.events("pandamart:phone:kea:open"), 0)
end)

T.test("native mode can open the shell without registering duplicate Luau tiles", function()
    T.clear_events()
    vise.events.emit("pandamart:phone:mode", { folder = false, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    T.wait(100)
    local events = T.events("pandamart:phone:shell")
    T.equal(events[#events].payload.action, "open")
    T.equal(#T.events("pandamart:phone:mart:ready"), 0)
    T.equal(#T.events("pandamart:phone:kea:ready"), 0)
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("account verification diagnostics are forwarded to the VISE log", function()
    T.reset()
    vise.events.emit("pandamart:money:diagnostic", { reason = "available balance", confirmed = false, wallet = false, bank = "100000,0", accounts = "33894998" })
    T.wait(100)
    T.equal(T.log_count("PandaMart money: account verification failed; reason=available balance"), 1)
end)

T.test("the PandaMart fallback puts Drugs under Properties without a standalone tab", function()
    T.clear_events()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    T.wait(100)
    local function selected(): string
        local events = T.events("pandamart:phone:shell")
        return events[#events].payload.selected
    end
    T.equal(selected(), "Vehicles")
    T.press("DOWN")
    T.wait(100)
    T.equal(selected(), "Properties")
    T.press("DOWN")
    T.wait(100)
    T.equal(selected(), "Services")
    T.press("DOWN")
    T.wait(100)
    T.equal(selected(), "Pets")
    T.press("DOWN")
    T.wait(100)
    T.equal(selected(), "Vehicles")
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("the shell warms and attaches a VISE phone target before drawing, then restores it", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    T.wait(100)
    local allocations = T.calls("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32,i32,i32,b")
    T.equal(allocations[1][1], 690)
    T.equal(allocations[1][2], 1206)
    T.equal(allocations[1][3], 28)
    T.wait(100)
    T.wait(100)
    local attached = T.calls("GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY", "h,i32,i32")
    T.equal(#attached, 1)
    T.equal(attached[1][2], 0)
    T.equal(attached[1][3], 9)
    local targets = T.calls("HUD::SET_TEXT_RENDER_ID", "i32")
    T.equal(targets[1][1], 9)
    T.equal(targets[2][1], 0)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.press("BACKSPACE")
    T.wait(100)
    local updates = T.calls("GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY", "h,i32,i32")
    T.equal(updates[2][3], 4)
    T.equal(#T.calls("GRAPHICS::_DEALLOCATE_RENDER_TARGET", "i32"), 1)
end)

T.test("duplicate Pandakea launches do not reset it and Back blocks the phone until released", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "kea" })
    T.press("ENTER")
    T.wait(100)
    local function latest()
        local events = T.events("pandamart:phone:shell")
        return events[#events].payload
    end
    T.equal(latest().screen, "detail")
    vise.events.emit("pandamart:phone:shell:open", { app = "kea" })
    T.wait(100)
    T.equal(latest().action, "select")
    T.equal(latest().screen, "detail")
    T.press("BACKSPACE")
    T.wait(100)
    T.equal(latest().action, "back")
    T.pad_hold("B")
    T.wait(100)
    T.equal(latest().action, "close")
    local count = #T.calls("PAD::DISABLE_CONTROL_ACTION", "i32,u32,b")
    T.equal(count > 0, true)
    T.wait(500)
    local controls = T.events("pandamart:phone:controls")
    T.equal(controls[#controls].payload.held, true)
    T.pad_release("B")
    T.wait(150)
    controls = T.events("pandamart:phone:controls")
    T.equal(controls[#controls].payload.held, false)
    T.reset()
    T.wait(200)
    T.equal(#T.calls("PAD::DISABLE_CONTROL_ACTION", "i32,u32,b"), 0)
end)

T.test("native pages replace the prototype and forward gameplay actions", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    vise.events.emit("pandamart:phone:page", {
        app = "mart", title = "Cars", root = false, back = true, start = 0, chosen = 1, total = 2,
        rows = { { kind = "item", label = "First" }, { kind = "item", label = "Second" } },
    })
    T.press("DOWN")
    T.wait(100)
    local actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "down")
    T.press("ENTER")
    T.wait(100)
    actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "accept")
    T.press("BACKSPACE")
    T.wait(100)
    actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "back")
    vise.events.emit("pandamart:phone:page", { app = "mart", title = "PandaMart", root = true, rows = {} })
    T.press("BACKSPACE")
    T.wait(100)
    local shells = T.events("pandamart:phone:shell")
    T.equal(shells[#shells].payload.action, "close")
end)

T.test("PandaMart category glyphs draw on tabs and rows with or without thumbnails", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    vise.events.emit("pandamart:phone:page", {
        app = "mart", title = "PandaMart", root = true, tabs = { "Vehicles", "Homes" }, tab = 1, tab_icons = { 0, 7 },
        icons = { key = "0x1234", name = "category_icons", w = 512, h = 256 }, chosen = 0,
        rows = {
            { kind = "item", label = "Homes", icon = 7, detail = "3 entries", thumb = { key = "0x5678", name = "home", w = 640, h = 360 } },
            { kind = "item", label = "Garages", icon = 6, detail = "2 entries" },
            { kind = "item", label = "Unknown" },
        },
    })
    T.wait(450)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.equal(T.log_count("drawing failed"), 0)
    for tab = 0, 2 do
        vise.events.emit("pandamart:phone:page", {
            app = "mart", title = "PandaMart", root = true, tabs = { "Vehicles", "Homes", "Businesses" }, tab = tab, tab_icons = { 0, 7, 8 },
            icons = { key = "0x1234", name = "category_icons", w = 512, h = 256 }, chosen = 0,
            rows = { { kind = "item", label = "Category", icon = 7 } },
        })
        T.wait(150)
        T.equal(T.log_count("drawing failed"), 0)
    end
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("controller and keyboard change the detected prompt device", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = false, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "kea" })
    T.pad_hold("A")
    T.wait(100)
    local devices = T.events("pandamart:phone:device")
    T.equal(devices[#devices].payload.device, "pad")
    T.pad_release("A")
    T.press("DOWN")
    T.wait(100)
    devices = T.events("pandamart:phone:device")
    T.equal(devices[#devices].payload.device, "keyboard")
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("X sorts product lists while Y stays out of app actions and world interactions stay enabled", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    vise.events.emit("pandamart:phone:page", { app = "mart", title = "Businesses", sort = "sort", root = false, page_size = 7, total = 15, start = 7, chosen = 7, rows = { { kind = "item", label = "Next page" } } })
    T.pad_press("Y")
    T.wait(100)
    T.equal(#T.events("pandamart:phone:action"), 0)
    local disabled = T.calls("PAD::DISABLE_CONTROL_ACTION", "i32,u32,b")
    local found = {}
    for _, row in disabled do found[row[2]] = true end
    T.equal(found[0xB73BCA77], nil)
    T.equal(found[0xF19BE385], nil)
    T.equal(found[0xF6BB7378], nil)
    T.equal(found[0x424BD2D2], nil)
    T.pad_press("X")
    T.wait(100)
    local actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "sort")
    T.press("Y")
    T.wait(100)
    T.equal(#T.events("pandamart:phone:action"), 1)
    T.press("X")
    T.wait(100)
    T.equal(#T.events("pandamart:phone:action"), 2)
    T.pad_press("DPAD_LEFT")
    T.wait(100)
    actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "left")
    T.pad_press("DPAD_RIGHT")
    T.wait(100)
    actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "right")
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("detail notes, notices, state rows and gallery navigation draw without a scope error", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    vise.events.emit("pandamart:phone:page", {
        app = "mart", title = "A very long business title that needs to wrap without clipping", root = false, back = true,
        back_to = "Businesses", chosen = 2, total = 4, page_size = 0, gallery = true, gallery_index = 2, gallery_count = 4, gallery_label = "Photo 3",
        logo = { key = "0x1234", name = "logo", w = 128, h = 128 },
        picture = { key = "0x1234", name = "exterior", w = 640, h = 360 }, picture2 = { key = "0x5678", name = "inside", w = 640, h = 360 },
        notice = "This is a long notification that must stay readable without covering the buttons or pagination.",
        footer = "PandaMart Private Clients. Discretion is included in the price.",
        rows = {
            { kind = "note", detail = "A long Services description that wraps within the available width and stays readable without overlapping anything else." },
            { kind = "state", label = "Takings waiting", value = "$6" },
            { kind = "button", label = "Buy", value = "$250,000" },
            { kind = "button", label = "Set waypoint" },
        },
    })
    T.wait(450)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.equal(T.log_count("drawing failed"), 0)
    T.press("LEFT")
    T.wait(100)
    local actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "left")
    T.press("RIGHT")
    T.wait(100)
    actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "right")
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("business purchase notices and long Unicode words keep drawing without another input", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    vise.events.emit("pandamart:phone:page", {
        app = "mart", title = "Bump & Grind Coffee", root = false, back = true, back_to = "Businesses",
        chosen = 1, total = 2, page_size = 0, sort = "sort",
        notice = "Bump & Grind Coffee is now yours, for $25,000. It pays $200 a day into BuckMe. Hold Y at its door to collect early.",
        rows = {
            { kind = "note", detail = "The coffee shop is yours. This description keeps wrapping even when there is no further controller input." },
            { kind = "item", label = "Averylongunbrokenbusinessname" .. string.rep("é", 35) .. " ending here" },
        },
    })
    T.wait(450)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.equal(T.log_count("drawing failed"), 0)
    T.clear_events()
    T.wait(450)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.equal(T.log_count("drawing failed"), 0)
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("owned business details and waypoint stay visible together in the compact phone layout", function()
    T.reset()
    local warnings = T.log_count("phone shell reached the VISE sprite limit")
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    vise.events.emit("pandamart:phone:page", {
        app = "mart", title = "Bump & Grind Coffee", root = false, back = true, back_to = "Businesses",
        compact = true, chosen = 4, total = 5, page_size = 0, kicker = "Listing 1 of 15 · Businesses",
        picture = { key = "0x1234", name = "business", w = 640, h = 360 },
        footer = "Discretion included.",
        rows = {
            { kind = "note", detail = "A steady trade and very tidy books. A coffee shop. Earns $900/day; pays for itself in 28 days. Safe: 2 days. BuckMe pays daily. Hold Y at its door to collect early." },
            { kind = "state", label = "Status", value = "Yours" },
            { kind = "state", label = "Takings waiting", value = "$20" },
            { kind = "button", label = "Upgrades", value = "0 of 3 installed" },
            { kind = "button", label = "Set waypoint" },
        },
    })
    T.wait(450)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.equal(T.log_count("drawing failed"), 0)
    local painted = T.events("pandamart:phone:painted")
    T.equal(painted[#painted].payload.sprites <= 340, true, "business sprites: " .. tostring(painted[#painted].payload.sprites))
    T.equal(T.log_count("phone shell reached the VISE sprite limit"), warnings)
    T.press("UP")
    T.wait(100)
    T.equal(T.events("pandamart:phone:action")[1].payload.action, "up")
    T.press("DOWN")
    T.wait(100)
    T.equal(T.events("pandamart:phone:action")[2].payload.action, "down")
    T.equal(T.log_count("drawing failed"), 0)
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("business upgrades keep the locked pastry counter and safe visible without hitting the sprite limit", function()
    T.reset()
    local warnings = T.log_count("phone shell reached the VISE sprite limit")
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    local page = {
        app = "mart", title = "Upgrades: Bump & Grind Coffee", root = false, back = true, back_to = "Back",
        compact = true, chosen = 3, total = 5, page_size = 0,
        picture = { key = "0x1234", name = "business", w = 640, h = 360 },
        footer = "Discretion included.",
        rows = {
            { kind = "note", detail = "Buy longer opening hours to unlock pastry counter." },
            { kind = "state", label = "Status", value = "0 of 3 installed" },
            { kind = "button", label = "Buy longer opening hours", value = "$3,400", detail = "Opens two hours longer. Earns $1,125/day." },
            { kind = "state", label = "Pastry counter", value = "$4,050" },
            { kind = "button", label = "Buy night safe", value = "$1,800", detail = "Takings wait four days instead of two." },
        },
    }
    vise.events.emit("pandamart:phone:page", page)
    T.wait(450)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.equal(T.log_count("drawing failed"), 0)
    local painted = T.events("pandamart:phone:painted")
    T.equal(painted[#painted].payload.sprites <= 340, true, "upgrade sprites: " .. tostring(painted[#painted].payload.sprites))
    T.equal(T.log_count("phone shell reached the VISE sprite limit"), warnings)
    page.chosen = 4
    vise.events.emit("pandamart:phone:page", page)
    T.wait(450)
    painted = T.events("pandamart:phone:painted")
    T.equal(painted[#painted].payload.sprites <= 340, true, "selected upgrade sprites: " .. tostring(painted[#painted].payload.sprites))
    T.equal(T.log_count("phone shell reached the VISE sprite limit"), warnings)
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("business galleries indicate extra photos and reserve room for the full description", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    vise.events.emit("pandamart:phone:shell:open", { app = "mart" })
    vise.events.emit("pandamart:phone:page", {
        app = "mart", title = "Salon Belle", root = false, back = true, back_to = "Businesses",
        compact = true, chosen = 1, gallery = true, gallery_index = 0, gallery_count = 2, gallery_label = "Exterior",
        picture = { key = "0x1234", name = "salon", w = 640, h = 360 },
        picture2 = { key = "0x5678", name = "salon_inside", w = 640, h = 360 },
        rows = {
            { kind = "note", detail = "A salon partnership. Earns $1,600/day; pays for itself in 32 days. Safe: 2 days. BuckMe pays daily. Hold Y at the sidewalk market to collect early. The venue stays open to the public. The partnership keeps the original staff and the salon remains available to customers." },
            { kind = "button", label = "Buy", value = "$50K" },
            { kind = "button", label = "Set waypoint" },
        },
    })
    T.wait(450)
    local painted = T.events("pandamart:phone:painted")
    local last = painted[#painted].payload
    T.equal(last.gallery, true)
    T.equal(last.gallery_count, 2)
    T.equal(last.gallery_caption, "1/2")
    T.equal(last.hero_height, 280)
    T.equal(last.note_height >= 134, true, "description height: " .. tostring(last.note_height))
    T.equal(T.log_count("drawing failed"), 0)
    T.press("RIGHT")
    T.wait(100)
    T.equal(T.events("pandamart:phone:action")[1].payload.action, "right")
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("large Pandakea department groups draw a bounded page and forward paging", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "kea" })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    local rows = {}
    for i = 1, 5 do rows[i] = { kind = "item", label = "Department " .. tostring(i), value = "8" } end
    vise.events.emit("pandamart:phone:page", {
        app = "kea", title = "Living & Seating", kicker = "6 departments", back = true, back_to = "Categories", root = false,
        logo = { key = "0x5678", name = "kea_logo", w = 256, h = 256 },
        page_size = 5, start = 0, chosen = 0, total = 40, rows = rows,
    })
    T.wait(450)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.equal(T.log_count("drawing failed"), 0)
    T.pad_press("DPAD_RIGHT")
    T.wait(100)
    local actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "right")
    T.press("BACKSPACE")
    T.wait(100)
end)

T.test("Pandakea product pages fit five fixed rows, sort with X and keep the footer visible", function()
    T.reset()
    vise.events.emit("pandamart:phone:mode", { folder = true, shell = true })
    vise.events.emit("pandamart:phone:shell:open", { app = "kea" })
    T.fake("PLAYER::PLAYER_PED_ID", "h", 1)
    T.fake("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "u32", 3)
    T.fake("ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "h", 2)
    T.fake("ENTITY::GET_ENTITY_MODEL", "u32", 3)
    T.fake("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32", 9)
    T.fake("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "i32", 0)
    T.fake("HUD::_GET_ENTITY_RENDER_TARGET_ID", "i32", 4)
    local rows = {}
    for i = 1, 5 do rows[i] = { kind = "item", label = "Product " .. tostring(i), detail = "CODE", value = "$100" } end
    vise.events.emit("pandamart:phone:page", {
        app = "kea", title = "Music room", back = true, back_to = "Departments", root = false,
        sort = "sort", kicker = "7 items · By price", footer = "Visit your home to preview items.",
        page_size = 5, start = 0, chosen = 0, total = 7, rows = rows,
    })
    T.wait(450)
    T.equal(#T.events("pandamart:phone:painted") > 0, true)
    T.equal(T.log_count("drawing failed"), 0)
    T.equal(T.log_count("phone shell reached the VISE sprite limit"), 0)
    T.pad_press("X")
    T.wait(100)
    local actions = T.events("pandamart:phone:action")
    T.equal(actions[#actions].payload.action, "sort")
    rows = { { kind = "item", label = "A very long final product name to wrap across two lines", detail = "CODE", value = "$10K" } }
    vise.events.emit("pandamart:phone:page", {
        app = "kea", title = "Music room", back = true, back_to = "Departments", root = false,
        sort = "sort", kicker = "7 items · By price", footer = "Visit your home to preview items.",
        page_size = 5, start = 5, chosen = 5, total = 7, rows = rows,
    })
    T.wait(450)
    T.equal(T.log_count("drawing failed"), 0)
    T.equal(T.log_count("phone shell reached the VISE sprite limit"), 0)
    vise.events.emit("pandamart:phone:page", {
        app = "kea", title = "Single page", back = true, back_to = "Departments", root = false,
        page_size = 5, start = 0, chosen = 2, total = 3, rows = rows,
    })
    T.wait(450)
    T.equal(T.log_count("drawing failed"), 0)
    vise.events.emit("pandamart:phone:page", {
        app = "kea", title = "One item", back = true, back_to = "Departments", root = false,
        page_size = 5, start = 0, chosen = 0, total = 1, rows = rows,
    })
    T.wait(450)
    T.equal(T.log_count("drawing failed"), 0)
    T.press("BACKSPACE")
    T.wait(100)
end)
