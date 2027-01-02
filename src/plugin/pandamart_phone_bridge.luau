--!strict
-- vise-apps only intercepts Luau phone registrations, not native DLL calls.
local ASK = "pandamart:phone:ask"
local MODE = "pandamart:phone:mode"
local ACK = "pandamart:phone:ack"
local STOCK_ICON = "0x59F80CD85776D231"
local apps = {
    { key = "mart", name = "pandamart.phone", label = "PandaMart", file = "pandamart-icon.png", picture = "pandamart_phone_icon" },
    { key = "kea", name = "pandakea.phone", label = "Pandakea", file = "pandakea-icon.png", picture = "pandakea_phone_icon" },
}
local mode: boolean? = nil
local shell_enabled = false
local furniture = true
local ids: { [string]: number } = {}
local acknowledged: { [string]: boolean } = {}
local next_ask = 0
local next_retry = 0
local elapsed = 0
local next_shell_drawn = 0
local hashes = {
    ["PLAYER::PLAYER_PED_ID"] = "0x6471F11FF69D8A77",
    ["MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED"] = "0xC9C4698B309482AE",
    ["ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND"] = "0x562E4C2A72A20A2F",
    ["ENTITY::_GET_ENTITY_ATTACHED_TO_PED_LEFT_HAND"] = "0xECDA45FE2912BC38",
    ["ENTITY::GET_ENTITY_MODEL"] = "0x6DEF2C9A2589560C",
    ["GRAPHICS::_ALLOCATE_RENDER_TARGET"] = "0x1C97BB4B57671734",
    ["GRAPHICS::_DEALLOCATE_RENDER_TARGET"] = "0xB349B42239365CDF",
    ["GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY"] = "0x8322B5196D98C143",
    ["HUD::SET_TEXT_RENDER_ID"] = "0xD72A98A81AAF321E",
    ["HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID"] = "0x92C93F43E72CA7D7",
    ["HUD::_GET_ENTITY_RENDER_TARGET_ID"] = "0x05DB53CE80F94EE6",
    ["GRAPHICS::SET_SCRIPT_GFX_DRAW_ORDER"] = "0xE374C7EB303387C6",
    ["PAD::DISABLE_CONTROL_ACTION"] = "0xF863094301664992",
}

local shell = { app = nil :: string?, stack = {} :: { number }, selected = 1 }
local shell_warned = false
local shell_sprite_warned = false
local release_hold = 0
local opening_accept = false
local phone_controls = {
    0x911CB09E, 0x0DC15ADD, 0x6319DB71, 0x4403F97F, 0xB1DA5574, 0x05CA7C52,
    0xAD7FCC5B, 0x1AF81D9E, 0xA65EBAB4, 0x65F9EC5B, 0x82A9B758, 0xDEB34313,
    0x43DBF61F, 0x37933367, 0xC7B5340A, 0x308588E6, 0x22A3B800, 0x156F7119,
    0xFBD7B3E6, 0xA4DB0458, 0x6DB8C62F, 0xD596CFB0, 0x771D6E13, 0x7C0162C0,
}
local kit_ok, Kit = pcall(require, "ui_kit_draw")
if not kit_ok then Kit = nil end
local input_ok, Input = pcall(require, "ui_kit_input")
if not input_ok then Input = nil end
local target = { id = -1, entity = nil :: string?, previous = -1, warm = 0, lost = 0 }
local mart_rows = { "Vehicles", "Properties", "Services", "Pets" }
local shell_rows: { [string]: { string } } = {
    mart = mart_rows,
    kea = { "Living room", "Bedroom", "Kitchen", "Storage" },
}
local shell_titles: { [string]: string } = { mart = "PandaMart", kea = "Pandakea" }
local page: any = nil
local device = "keyboard"
local last_device = -1

local function emit(name: string, data: any)
    pcall(vise.events.emit, name, data)
end

local function set_device(now: string)
    if now ~= device then
        device = now
        emit("pandamart:phone:device", { device = device })
    end
    last_device = elapsed
end

local function shell_event(action: string)
    local app = shell.app
    if app == nil then return end
    local rows = shell_rows[app]
    local selected = if #shell.stack == 0 then rows[shell.selected] else rows[shell.stack[1]]
    emit("pandamart:phone:shell", { app = app, action = action, screen = if #shell.stack == 0 then "home" else "detail", selected = selected, device = device })
end

local function shell_open(app: string)
    if shell.app == app then return end
    shell.app = app
    page = nil
    shell.stack = {}
    shell.selected = 1
    release_hold = 0
    local input = vise.input
    if type(input) == "table" then
        local ok, down = pcall(input.pad_is_down, "A")
        opening_accept = ok and down == true
        local key_ok, key_down = pcall(input.is_down, "ENTER")
        opening_accept = opening_accept or (key_ok and key_down == true)
    end
    emit("pandamart:phone:device", { device = device })
    shell_event("open")
end

local function shell_close(protect: boolean?)
    if shell.app == nil then return end
    shell_event("close")
    shell.app = nil
    page = nil
    shell.stack = {}
    shell.selected = 1
    opening_accept = false
    if protect == true then
        release_hold = 0.08
        emit("pandamart:phone:controls", { held = true })
    end
end

local function shell_back()
    if #shell.stack > 0 then
        shell.selected = table.remove(shell.stack) or 1
        shell_event("back")
    else
        shell_close(true)
    end
end

local function shell_select()
    if shell.app == nil or #shell.stack ~= 0 then return end
    if shell_rows[shell.app][shell.selected] == nil then return end
    table.insert(shell.stack, shell.selected)
    shell_event("select")
end

local function shell_action(action: string)
    if shell.app == nil then return end
    if page ~= nil then
        if action == "back" and page.root == true then
            shell_close(true)
        else
            emit("pandamart:phone:action", { app = shell.app, action = action })
        end
    end
end

local function shell_input()
    if shell.app == nil then return end
    local input = vise.input
    if type(input) ~= "table" then return end
    local function held(key: string, pad: string): boolean
        local ok, value = pcall(input.is_down, key)
        if ok and value == true then return true end
        local okp, valuep = pcall(input.pad_is_down, pad)
        return okp and valuep == true
    end
    local function pressed(key: string, pad: string): boolean
        local ok, value = pcall(input.just_pressed, key)
        if ok and value == true then set_device("keyboard") return true end
        local okp, valuep = pcall(input.pad_just_pressed, pad)
        if okp and valuep == true then set_device("pad") return true end
        return false
    end
    local up = pressed("UP", "DPAD_UP")
    local down = pressed("DOWN", "DPAD_DOWN")
    local left = pressed("LEFT", "DPAD_LEFT")
    local right = pressed("RIGHT", "DPAD_RIGHT")
    local previous = pressed("Q", "LB")
    local next_tab = pressed("E", "RB")
    if page ~= nil then
        if up then shell_action("up") elseif down then shell_action("down")
        elseif left then shell_action("left") elseif right then shell_action("right")
        elseif previous then shell_action("previous") elseif next_tab then shell_action("next")
        elseif pressed("X", "X") and page.sort == "sort" then shell_action("sort")
        elseif pressed("ENTER", "A") then
            if opening_accept then
                if not held("ENTER", "A") then opening_accept = false end
            else shell_action("accept") end
        elseif pressed("BACKSPACE", "B") or pressed("ESCAPE", "B") then shell_action("back") end
        if opening_accept and not held("ENTER", "A") then opening_accept = false end
        return
    end
    if up or down then
        if #shell.stack == 0 then
            local count = #shell_rows[shell.app]
            if count == 0 then return end
            shell.selected = if up then ((shell.selected - 2 + count) % count) + 1 else (shell.selected % count) + 1
            shell_event("move")
        end
    elseif pressed("ENTER", "A") then
        if opening_accept then
            if not held("ENTER", "A") then opening_accept = false end
        else
            shell_select()
        end
    elseif pressed("BACKSPACE", "B") or pressed("ESCAPE", "B") then
        shell_back()
    end
    if opening_accept and not held("ENTER", "A") then opening_accept = false end
end

local function call(name: string, sig: string, ...: any): (boolean, any)
    return pcall(vise.native.call, hashes[name] or name, sig, ...)
end

local function shell_buttons_held(): boolean
    local input = vise.input
    if type(input) ~= "table" then return false end
    for _, key in { "ENTER", "BACKSPACE", "ESCAPE", "X" } do
        local ok, down = pcall(input.is_down, key)
        if ok and down == true then return true end
    end
    for _, key in { "A", "B", "X" } do
        local ok, down = pcall(input.pad_is_down, key)
        if ok and down == true then return true end
    end
    return false
end

local function shell_block_controls()
    for _, control in phone_controls do
        call("PAD::DISABLE_CONTROL_ACTION", "i32,u32,b->", 0, control, false)
    end
end

local function shell_log(text: string)
    if type(vise.log) == "function" then vise.log("PandaMart phone shell: " .. text) end
end

local function shell_release()
    if target.entity ~= nil and target.previous >= 0 then
        call("GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY", "h,i32,i32->i32", target.entity, 0, target.previous)
    end
    if target.id >= 0 then call("GRAPHICS::_DEALLOCATE_RENDER_TARGET", "i32->", target.id) end
    target.id, target.entity, target.previous, target.warm, target.lost = -1, nil, -1, 0, 0
end

local function shell_entity(): string?
    local ok, ped = call("PLAYER::PLAYER_PED_ID", "->h")
    if not ok or type(ped) ~= "string" or not vise.native.handle_valid(ped) then return nil end
    local okm, model = call("MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED", "h->u32", ped)
    if not okm or type(model) ~= "number" or model == 0 then return nil end
    for _, name in { "ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND", "ENTITY::_GET_ENTITY_ATTACHED_TO_PED_LEFT_HAND" } do
        local found, entity = call(name, "h->h", ped)
        if found and type(entity) == "string" and vise.native.handle_valid(entity) then
            local okc, current = call("ENTITY::GET_ENTITY_MODEL", "h->u32", entity)
            if okc and current == model then return entity end
        end
    end
    return nil
end

local function shell_image(p: any, x: number, y: number, w: number, h: number)
    if type(p) ~= "table" or type(p.key) ~= "string" then return end
    local pw, ph = p.w, p.h
    if type(pw) ~= "number" or type(ph) ~= "number" or pw <= 0 or ph <= 0 then
        Kit.image(p, x, y, w, h)
        return
    end
    local aspect = pw / ph
    local target = w / h
    local u, v = 1, 1
    if aspect > target then u = target / aspect else v = aspect / target end
    Kit.image(p, x, y, w, h, nil, { (1 - u) / 2, (1 - v) / 2, (1 + u) / 2, (1 + v) / 2 })
end

local function shell_icon(index: any, x: number, y: number, side: number, color: any): boolean
    if type(index) ~= "number" or index < 0 or index >= 32 or type(page) ~= "table" or type(page.icons) ~= "table" or type(page.icons.key) ~= "string" then return false end
    local col, row = index % 8, math.floor(index / 8)
    Kit.image(page.icons, x, y, side, side, color, { col / 8, row / 4, (col + 1) / 8, (row + 1) / 4 })
    return true
end

local function shell_art(id: any, x: number, y: number, w: number, h: number)
    if type(id) ~= "number" or id < 0 then return end
    Kit.rect(x, y, w, h, { 226, 235, 244, 1 })
    Kit.text("#" .. tostring(id + 1), x + w / 2, y + h * 0.4, { size = math.min(24, h * 0.25), color = { 13, 44, 81, 1 }, align = "center" })
end

local function shell_text(text: string, x: number, y: number, width: number, size: number, color: any, face: string?, wrap: boolean?)
    local opts: any = { size = size, color = color, face = face }
    if wrap == true then opts.wrap = width else opts.max_width = width end
    return Kit.text(text, x, y, opts)
end

-- VISE has no utf8 library; split only at complete character boundaries.
local function shell_characters(text: string): { string }
    local chars = {}
    local at = 1
    while at <= #text do
        local lead = string.byte(text, at)
        local length = 1
        if lead >= 0xC2 and lead <= 0xDF then length = 2
        elseif lead >= 0xE0 and lead <= 0xEF then length = 3
        elseif lead >= 0xF0 and lead <= 0xF4 then length = 4 end
        local finish = at + length - 1
        if finish > #text then length = 1 end
        for i = at + 1, at + length - 1 do
            local byte = string.byte(text, i)
            if byte < 0x80 or byte > 0xBF then length = 1 break end
        end
        if length > 1 then
            local second = string.byte(text, at + 1)
            if (lead == 0xE0 and second < 0xA0) or (lead == 0xED and second > 0x9F)
                or (lead == 0xF0 and second < 0x90) or (lead == 0xF4 and second > 0x8F) then length = 1 end
        end
        table.insert(chars, string.sub(text, at, at + length - 1))
        at += length
    end
    return chars
end

local function shell_fit(text: string, width: number, size: number, face: string?): string
    if Kit.measure(text, size, face) <= width then return text end
    local fit = ""
    for _, char in shell_characters(text) do
        local next_text = fit .. char
        if Kit.measure(next_text .. "...", size, face) > width then break end
        fit = next_text
    end
    return fit .. "..."
end

local function shell_lines(text: string, width: number, size: number, face: string?): { string }
    local lines = {}
    for line in string.gmatch(text .. "\n", "([^\n]*)\n") do
        local current = ""
        for word in string.gmatch(line, "%S+") do
            local next_text = if current == "" then word else current .. " " .. word
            if current ~= "" and Kit.measure(next_text, size, face) > width then
                table.insert(lines, current)
                current = ""
            end
            if Kit.measure(word, size, face) > width then
                for _, char in shell_characters(word) do
                    if current ~= "" and Kit.measure(current .. char, size, face) > width then
                        table.insert(lines, current)
                        current = ""
                    end
                    current ..= char
                end
            else
                current = if current == "" then word else current .. " " .. word
            end
        end
        if current ~= "" then table.insert(lines, current) end
    end
    return lines
end

local function shell_notice_height(text: string, width: number): number
    return math.min(66, math.max(48, #shell_lines(text, width - 68, 22) * 26 + 14))
end

local function shell_short_price(value: string): string
    local amount = string.match(value, "^%$([%d,]+)$")
    if amount == nil then return value end
    local number = tonumber((string.gsub(amount, ",", "")))
    if number == nil then return value end
    if number >= 1000000 then
        local n = number / 1000000
        return "$" .. (if n % 1 == 0 then tostring(n) else string.format("%.2f", n):gsub("0+$", ""):gsub("%.$", "")) .. "M"
    elseif number >= 10000 then
        local n = number / 1000
        return "$" .. (if n % 1 == 0 then tostring(n) else string.format("%.1f", n):gsub("0+$", ""):gsub("%.$", "")) .. "K"
    end

    return value
end

local function shell_title(text: string, x: number, y: number, width: number, color: any)
    local size = 34
    if Kit.measure(text, size, "bold") > width then size = 29 end
    if Kit.measure(text, size, "bold") > width then size = 25 end
    if Kit.measure(text, size, "bold") > width then
        local lines = shell_lines(text, width, size, "bold")
        if #lines > 2 then
            size = 21
            lines = shell_lines(text, width, size, "bold")
        end
        for i = 1, math.min(2, #lines) do
            local line = if i == 2 and #lines > 2 then shell_fit(lines[i] .. " " .. table.concat(lines, " ", i + 1), width, size, "bold") else lines[i]
            Kit.text(line, x, y + (i - 1) * (size + 3), { size = size, face = "bold", color = color })
        end
        return math.min(2, #lines) * (size + 3) + 6
    end
    Kit.text(text, x, y, { size = size, face = "bold", color = color })
    return 42
end

local function shell_gallery_caption(index: number, count: number, label: string, compact: boolean?): string
    count = math.max(2, count)
    local caption = tostring(math.clamp(index + 1, 1, count)) .. "/" .. tostring(count)
    if compact ~= true then caption = label .. "  " .. caption end
    return caption
end

local function shell_hero_height(compact: boolean?): number
    return if compact == true then 280 else 220
end

local function shell_row_height(row: any, width: number, compact: boolean?, business: boolean?): number
    if row.kind == "note" then
        if type(row.detail) ~= "string" or row.detail == "" then return 0 end
        local label = if type(row.label) == "string" and row.label ~= "" then 30 else 0
        local size = if business == true then 20 else 24
        local line = if business == true then 24 else 29
        local detail_width = if business == true then width - 60 else width - 50
        return #shell_lines(row.detail, detail_width, size) * line + 14 + label
    end
    if row.kind == "state" and type(row.value) == "string" then return if business == true then 42 else 52 end
    if row.kind == "state" and (type(row.label) ~= "string" or row.label == "") then
        return if type(row.detail) == "string" and row.detail ~= "" then 48 else 0
    end
    if row.kind == "bar" then return 60 end
    if business == true then
        if row.kind == "button" then return if type(row.detail) == "string" and row.detail ~= "" then 62 else 54 end
        if row.kind == "state" then return 42 end
    end
    if compact == true and shell.app == "mart" then return 66 end
    if type(row.detail) == "string" and row.detail ~= "" then return 78 end
    return 74
end

local function shell_list_height(count: number, room: number): number
    if count <= 0 then return 0 end
    return math.min(115, math.max(64, math.floor((math.min(room, 650) - 6 * (count - 1)) / count)))
end

local function shell_first_row(list: boolean, chosen: number, heights: { number }, room: number, business: boolean?): number
    if list or chosen < 0 or chosen >= #heights then return 0 end
    if business == true then
        local total = 0
        for i, height in heights do
            total += height
            if i < #heights then total += 6 end
        end
        if total <= room then return 0 end
    end
    local gap = if business == true then 6 else 8
    local first = chosen
    local used = heights[chosen + 1]
    for i = chosen, 1, -1 do
        if used + heights[i] + gap > room then break end
        first = i - 1
        used += heights[i] + gap
    end
    return first
end

local function shell_card(x: number, y: number, w: number, h: number, color: any, selected: boolean?)
    if selected == true then
        Kit.frame(x, y, w, h, 3, color)
    else
        Kit.rect(x, y, w, h, color)
    end
end

local function shell_prompt_buttons()
    Kit.rect(0, 1000, Kit.width(), 80, if shell.app == "kea" then { 0, 76, 167, 1 } else { 19, 29, 40, 1 })
    local white = { 245, 248, 251, 1 }
    if device == "pad" then
        if not Kit.icon("btn_a", 28, 1021, 36, 36) then Kit.text("A", 28, 1025, { size = 25, color = white }) end
        Kit.text("Select", 76, 1026, { size = 25, color = white })
        if not Kit.icon("btn_b", 220, 1021, 36, 36) then Kit.text("B", 220, 1025, { size = 25, color = white }) end
        Kit.text("Back", 268, 1026, { size = 25, color = white })
        if page ~= nil and page.sort == "sort" then
            if not Kit.icon("btn_x", 380, 1021, 36, 36) then Kit.text("X", 380, 1025, { size = 25, color = white }) end
            Kit.text("Sort", 428, 1026, { size = 25, color = white })
        end
    else
        local accept = if Input ~= nil then Input.name("accept") else "Enter"
        local back = if Input ~= nil then Input.name("back") else "Backspace"
        Kit.text(accept .. " Select    " .. back .. " Back", 28, 1024, { size = 25, color = white, max_width = Kit.width() - 56 })
        if page ~= nil and page.sort == "sort" then Kit.text("X Sort", 420, 1024, { size = 25, color = white }) end
    end
end

local function shell_pagination()
    if page == nil or type(page.page_size) ~= "number" or page.page_size <= 0 or type(page.total) ~= "number" or page.total <= 0 then return end
    local width = Kit.width()
    local total = page.total
    local color = if shell.app == "kea" then { 13, 44, 81, 1 } else { 205, 219, 230, 1 }
    if type(page.chosen) == "number" and page.chosen >= 0 then
        local chosen = math.clamp(page.chosen + 1, 1, total)
        Kit.text(tostring(chosen) .. "/" .. tostring(total), width - 25, 975, { size = 20, color = color, align = "right" })
    end
    local pages = math.max(1, math.ceil(total / page.page_size))
    if pages <= 1 then return end
    local at = math.clamp(math.floor((page.start or 0) / page.page_size) + 1, 1, pages)
    Kit.text("<", width / 2 - 65, 970, { size = 25, color = color })
    Kit.text(tostring(at) .. "/" .. tostring(pages), width / 2, 975, { size = 20, color = color, align = "center" })
    Kit.text(">", width / 2 + 50, 970, { size = 25, color = color })
end

local function shell_footer(width: number, header: any, accent: any, muted: any, white: any)
    if page == nil then return end
    if type(page.notice) == "string" and page.notice ~= "" then
        local h = shell_notice_height(page.notice, width)
        if page.compact == true then Kit.rect(18, 908, width - 36, h, header)
        else Kit.round_rect(18, 908, width - 36, h, 8, header) end
        local edge = if page.refused == true then { 238, 111, 111, 1 } else accent
        Kit.rect(18, 908, 4, h, edge)
        local lines = shell_lines(page.notice, width - 68, 22)
        for i = 1, math.min(2, #lines) do
            local line = if i == 2 and #lines > 2 then shell_fit(table.concat(lines, " ", i), width - 68, 22) else lines[i]
            Kit.text(line, 34, 914 + (i - 1) * 26, { size = 22, color = white })
        end
    elseif type(page.footer) == "string" and page.footer ~= "" then
        local lines = shell_lines(page.footer, width - 50, 20)
        for i = 1, math.min(2, #lines) do
            local line = if i == 2 and #lines > 2 then shell_fit(table.concat(lines, " ", i), width - 50, 20) else lines[i]
            Kit.text(line, 25, 920 + (i - 1) * 23, { size = 20, color = muted })
        end
    end
end

local function shell_paint()
    local app = shell.app
    if app == nil or Kit == nil then return end
    local width = Kit.width()
    local white = { 245, 248, 251, 1 }
    local muted = if app == "kea" then { 75, 102, 136, 1 } else { 154, 173, 187, 1 }
    local accent = if app == "kea" then { 255, 219, 52, 1 } else { 67, 194, 161, 1 }
    local bg = if app == "kea" then { 244, 245, 241, 1 } else { 12, 17, 24, 1 }
    local header = if app == "kea" then { 0, 76, 167, 1 } else { 19, 29, 40, 1 }
    local ink = if app == "kea" then { 13, 44, 81, 1 } else white
    local card = if app == "kea" then { 255, 255, 255, 1 } else { 25, 38, 52, 1 }
    Kit.rect(0, 0, width, 1080, bg)
    Kit.rect(0, 0, width, 110, header)
    shell_prompt_buttons()
    shell_footer(width, header, accent, muted, white)
    shell_pagination()
    local logo = if page ~= nil then page.logo else nil
    local has_logo = type(logo) == "table" and type(logo.key) == "string"
    if app == "kea" then
        Kit.round_rect(18, 20, 218, 68, 34, accent)
        if has_logo then shell_image(logo, 27, 29, 50, 50) end
        local brand_x = if has_logo then 151 else 127
        local brand_size = if has_logo then 25 else 30
        Kit.text("PANDAKEA", brand_x, 36, { size = brand_size, face = "heavy", color = { 0, 58, 133, 1 }, align = "center" })
    else
        if has_logo then shell_image(logo, 18, 22, 66, 66) end
        local title_x = if has_logo then 95 else 25
        Kit.text("PandaMart", title_x, 30, { size = 38, face = "bold", color = white })
    end
    if page ~= nil and type(page.money) == "string" then
        Kit.text(page.money, width - 22, 38, { size = 27, face = "bold", color = white, align = "right" })
    end
    Kit.rect(0, 107, width, 3, accent)
    local y = 125
    if page ~= nil then
        if type(page.tabs) == "table" and #page.tabs > 0 then
            local current = math.clamp((page.tab or 0) + 1, 1, #page.tabs)
            if device == "pad" then
                if not Kit.icon("btn_lb", 22, 123, 36, 28) then Kit.text("LB", 22, 125, { size = 24, color = muted }) end
            else Kit.text("Q", 22, 125, { size = 24, color = muted }) end
            local label = page.tabs[current]
            local icon = if type(page.tab_icons) == "table" then page.tab_icons[current] else nil
            if type(icon) == "number" and type(page.icons) == "table" then
                local text_width = Kit.measure(label, 29, "bold")
                local x = width / 2 - (text_width + 40) / 2
                -- The atlas tile has inset artwork; capline aligns the visible text and icon.
                shell_icon(icon, x, 118, 36, ink)
                Kit.text(label, x + 40, 125, { size = 29, face = "bold", color = ink, capline = true })
            else
                Kit.text(label, width / 2, 125, { size = 29, face = "bold", color = ink, align = "center", capline = true })
            end
            if device == "pad" then
                if not Kit.icon("btn_rb", width - 58, 123, 36, 28) then Kit.text("RB", width - 22, 125, { size = 24, color = muted, align = "right" }) end
            else Kit.text("E", width - 22, 125, { size = 24, color = muted, align = "right" }) end
            y = 170
        elseif page.back == true and type(page.back_to) == "string" then
            Kit.text("< " .. page.back_to, 25, y, { size = 24, color = muted })
            y += 38
        end
        if type(page.title) == "string" and page.title ~= "" then
            if page.title ~= "PandaMart" then
                y += shell_title(page.title, 25, y, width - 50, ink)
            end
        end
        local hero = if page.sort == "sort" then nil else page.picture or page.art
        local hero_height = shell_hero_height(page.compact == true)
        if type(hero) == "table" and type(hero.key) == "string" then
            -- Business photos must not be dropped when a purchase notice uses the sprite budget.
            shell_image(hero, 18, y, width - 36, hero_height)
            if page.gallery == true then
                local bar = if page.compact == true then 34 else 38
                Kit.rect(18, y + hero_height - bar, width - 36, bar, header)
                Kit.text("<", 30, y + hero_height - bar + 5, { size = 25, color = white })
                local index = (page.gallery_index or 0) + 1
                local count = page.gallery_count or 2
                local label = page.gallery_label or (if index == 2 then "Inside" else "Exterior")
                local caption = shell_gallery_caption(index - 1, count, label, page.compact == true)
                Kit.text(caption, width / 2, y + hero_height - bar + 5, { size = 22, color = white, align = "center" })
                Kit.text(">", width - 30, y + hero_height - bar + 5, { size = 25, color = white, align = "right" })
            end
            y += hero_height + 5
        elseif type(page.art_id) == "number" and page.art_id >= 0 then
            shell_art(page.art_id, 18, y, width - 36, 220)
            y += 225
        elseif type(page.no_picture) == "string" then
            Kit.text(page.no_picture, 25, y + 8, { size = 24, color = muted, max_width = width - 50 })
            y += 38
        end
        if type(page.kicker) == "string" and page.kicker ~= "" then
            local lines = shell_lines(page.kicker, width - 50, 22)
            for i, line in lines do
                if i <= 2 then Kit.text(line, 25, y + (i - 1) * 25, { size = 22, color = muted }) end
            end
            y += math.min(#lines, 2) * 25 + 7
        end
        local rows = page.rows or {}
        local chosen = (page.chosen or -1) - (page.start or 0)
        if page.sort == "sort" and app == "mart" and chosen >= 0 and chosen < #rows then
            local selected = rows[chosen + 1]
            if type(selected) == "table" then
                local preview_y = y
                Kit.rect(18, preview_y, width - 36, 142, card)
                local tx = 36
                if type(selected.thumb) == "table" and type(selected.thumb.key) == "string" then
                    shell_image(selected.thumb, 25, preview_y + 8, 190, 126)
                    tx = 230
                end
                local label = selected.label or ""
                local size = 28
                if Kit.measure(label, size, "bold") > width - tx - 20 then size = 23 end
                local lines = shell_lines(label, width - tx - 20, size, "bold")
                for i = 1, math.min(2, #lines) do
                    local line = if i == 2 and #lines > 2 then shell_fit(table.concat(lines, " ", i), width - tx - 20, size, "bold") else lines[i]
                    Kit.text(line, tx, preview_y + 10 + (i - 1) * (size + 2), { size = size, face = "bold", color = ink })
                end
                if type(selected.value) == "string" then
                    shell_text(shell_short_price(selected.value), tx, preview_y + 70, width - tx - 20, 25, accent, "bold")
                elseif type(selected.tag) == "string" then
                    shell_text(selected.tag, tx, preview_y + 70, width - tx - 20, 23, muted)
                end
                if type(selected.detail) == "string" then
                    shell_text(selected.detail, tx, preview_y + 105, width - tx - 20, 20, muted)
                end
                y += 152
            end
        end
        local inside = page.gallery ~= true and type(page.picture2) == "table" and type(page.picture2.key) == "string"
        local footer = type(page.footer) == "string" and page.footer ~= ""
        local notice = type(page.notice) == "string" and page.notice ~= ""
        local bottom = if notice then 900 elseif footer then 910 elseif inside then 760 else 940
        local heights: { number } = {}
        local list = rows[1] ~= nil and rows[1].kind == "item"
        local art_rows = 0
        for _, row in rows do
            if row.kind == "item" and ((type(row.art_id) == "number" and row.art_id >= 0) or type(row.thumb) == "table" or type(row.art) == "table" or type(row.icon) == "number") then art_rows += 1 end
        end
        for i, row in rows do
            heights[i] = shell_row_height(row, width, page.sort == "sort", page.compact == true)
        end
        if list and app == "kea" and #rows > 0 then
            local room = bottom - y
            local available = if type(page.page_size) == "number" and page.page_size > 0 then math.min(room, 650) else room
            local capacity = if type(page.page_size) == "number" and page.page_size > 0 then page.page_size else #rows
            local fixed = shell_list_height(capacity, available)
            for i, row in rows do if row.kind == "item" then heights[i] = fixed end end
        end
        local first = shell_first_row(list, chosen, heights, bottom - y, page.compact == true)
        local last = #rows
        local ry = y
        for i = first + 1, last do
            local row = rows[i]
            local height = heights[i]
            if height == 0 then continue end
            if ry + height > bottom then break end
            local selected = i - 1 == chosen
            local row_bg = if selected and app == "kea" then accent else card
            if row.kind == "item" or row.kind == "button" then
                shell_card(18, ry, width - 36, height, row_bg)
            elseif row.kind == "state" or row.kind == "bar" then
                Kit.rect(25, ry, width - 50, 1, { 64, 82, 98, 1 })
            end
            if selected and app == "mart" and (row.kind == "item" or row.kind == "button") then
                if page.compact == true then
                    Kit.rect(18, ry, 6, height, accent)
                    Kit.rect(24, ry, width - 42, 3, accent)
                else
                    shell_card(18, ry, width - 36, height, accent, true)
                end
            end
            local tx = 36
            if row.kind == "note" or row.kind == "state" or row.kind == "bar" then tx = 25 end
            local row_ink = if row.disabled == true then muted else ink
            local art = row.thumb or row.art
            if type(art) == "table" and type(art.key) == "string" then
                local side = math.min(if app == "kea" then 100 else 90, height - 14)
                shell_image(art, 28, ry + (height - side) / 2, side, side)
                tx = 28 + side + 12
            elseif type(row.art_id) == "number" and row.art_id >= 0 then
                local side = math.min(if app == "kea" then 100 else 90, height - 14)
                shell_art(row.art_id, 28, ry + (height - side) / 2, side, side)
                tx = 28 + side + 12
            end
            if type(row.icon) == "number" and (type(art) ~= "table" or type(art.key) ~= "string") then
                if shell_icon(row.icon, 30, ry + (height - 44) / 2, 44, row_ink) then tx = 88 end
            elseif type(row.icon) == "number" and type(art) == "table" and type(art.key) == "string" then
                if type(page.icons) == "table" and type(page.icons.key) == "string" then
                    local side = math.min(if app == "kea" then 100 else 90, height - 14)
                    Kit.rect(28 + side - 31, ry + (height + side) / 2 - 31, 30, 30, card)
                    shell_icon(row.icon, 28 + side - 30, ry + (height + side) / 2 - 30, 28, white)
                end
            end
            if list and art_rows > 0 and tx == 36 then tx = if app == "kea" then 110 else 100 end
            if row.kind == "note" or row.kind == "state" then
                if type(row.label) == "string" and row.label ~= "" then
                    local reserve = if type(row.value) == "string" then 155 else 35
                    shell_text(row.label, tx, ry + 8, width - tx - reserve, 26, row_ink, "bold")
                end
                if type(row.detail) == "string" then
                    local size = if page.compact == true then 20 else 24
                    local step = if page.compact == true then 24 else 29
                    local dy = if type(row.label) == "string" and row.label ~= "" then 36 else 8
                    local lines = shell_lines(row.detail, width - tx - 35, size)
                    for n, line in lines do
                        if dy + (n - 1) * step + size <= height then
                            Kit.text(line, tx, ry + dy + (n - 1) * step, { size = size, color = muted })
                        end
                    end
                end
            else
                local reserve = if type(row.value) == "string" then 140 else 52
                local label_width = width - tx - reserve
                if type(row.value) == "string" and #row.value > 10 then label_width -= 20 end
                local label_y = if row.kind == "item" and type(row.detail) ~= "string" then ry + (height - 29) / 2 else ry + 8
                if app == "kea" and row.kind == "item" then
                    local lines = shell_lines(row.label or "", label_width, 29, "bold")
                    if type(row.detail) ~= "string" then label_y = ry + (height - (math.min(#lines, 2) * 31 - 2)) / 2 end
                    for n = 1, math.min(2, #lines) do
                        local line = if n == 2 and #lines > 2 then shell_fit(table.concat(lines, " ", n), label_width, 29, "bold") else lines[n]
                        Kit.text(line, tx, label_y + (n - 1) * 31, { size = 29, face = "bold", color = row_ink })
                    end
                else
                    shell_text(row.label or "", tx, label_y, label_width, 29, row_ink, "bold")
                end
                if type(row.detail) == "string" then
                    local dy = if height >= 105 then 76 elseif height >= 78 then 43 elseif page.compact == true then 32 else 36
                    local size = if page.sort == "sort" or page.compact == true then 20 else 23
                    local detail_width = if page.compact == true then width - tx - 35 else label_width
                    shell_text(row.detail, tx, ry + dy, detail_width, size, muted)
                end
            end
            if type(row.value) == "string" then
                if row.kind ~= "note" then
                    local value = shell_short_price(row.value)
                    local size = 24
                    if #value > 10 then size = 21 end
                    if #value > 14 then size = 18 end
                    local value_y = if row.kind == "item" then ry + (height - size) / 2 else ry + 13
                    Kit.text(value, width - 30, value_y, { size = size, face = "bold", color = row_ink, align = "right", max_width = 155 })
                end
            elseif row.more == true and row.kind ~= "note" then Kit.text(">", width - 35, ry + (height - 28) / 2, { size = 28, color = muted, align = "right" }) end
            if type(row.tag) == "string" then
                local tag_y = if type(row.value) == "string" then ry + 43 else ry + 16
                if type(row.value) == "string" and height >= 105 then tag_y = ry + 78 end
                Kit.text(row.tag, width - 35, tag_y, { size = 19, color = muted, align = "right", max_width = 110 })
            end
            if row.kind == "bar" then
                shell_text(row.label or "", tx, ry + 8, width - tx - 155, 24, muted)
                Kit.rect(tx, ry + 42, width - tx - 35, 5, muted)
                Kit.rect(tx, ry + 42, (width - tx - 35) * math.clamp(row.fill or 0, 0, 1), 5, accent)
            end
            ry += height + 6
        end
        if inside then
            local iy = ry + 5
            shell_image(page.picture2, 18, iy, width - 36, 150)
            Kit.text("Inside", 30, iy + 8, { size = 24, color = white })
        end
    elseif #shell.stack == 0 then
        for i, row in shell_rows[app] do
            local ry = 140 + (i - 1) * 105
            shell_card(18, ry, width - 36, 88, card)
            if i == shell.selected then
                shell_card(18, ry, width - 36, 88, accent, true)
            end
            Kit.text(row, 42, ry + 25, { size = 34, color = ink })
        end
    else
        local row = shell_rows[app][shell.stack[1]]
        Kit.text(row, 30, 155, { size = 42, face = "bold", color = ink })
        Kit.text("Loading catalog...", 30, 240, { size = 28, color = muted })
    end
end

local function shell_draw(dt: number)
    if shell.app == nil then
        if target.id >= 0 then shell_release() end
        return
    end
    if Kit == nil then
        if not shell_warned then shell_warned = true shell_log("VISE ui_kit_draw is unavailable") end
        return
    end
    local entity = shell_entity()
    if entity == nil then
        target.lost += dt
        if target.lost > 3 then
            shell_log("no phone entity to draw on")
            shell_close()
            shell_release()
        end
        return
    end
    target.lost = 0
    if target.entity ~= nil and target.entity ~= entity then shell_release() end
    if target.id < 0 then
        local ok, id = call("GRAPHICS::_ALLOCATE_RENDER_TARGET", "i32,i32,i32,b->i32", 690, 1206, 28, false)
        if not ok or type(id) ~= "number" or id < 0 then
            if not shell_warned then shell_warned = true shell_log("could not allocate a 690x1206 phone target") end
            return
        end
        target.id = id
        shell_log("allocated phone target " .. tostring(id))
    end
    local ok, default = call("HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID", "->i32")
    local previous = if ok and type(default) == "number" then default else 0
    Kit.begin_frame(dt)
    Kit.set_screen(690, 1206)
    call("HUD::SET_TEXT_RENDER_ID", "i32->", target.id)
    local painted, why = pcall(shell_paint)
    call("HUD::SET_TEXT_RENDER_ID", "i32->", previous)
    if painted and Kit.full() and not shell_sprite_warned then
        shell_sprite_warned = true
        shell_log("phone shell reached the VISE sprite limit (" .. tostring(Kit.count()) .. " pieces)")
    end
    Kit.end_frame()
    if not painted then
        if not shell_warned then shell_warned = true shell_log("drawing failed: " .. tostring(why)) end
        return
    end
    target.warm += 1
    if target.entity == nil and target.warm >= 3 then
        local found, was = call("HUD::_GET_ENTITY_RENDER_TARGET_ID", "h,i32->i32", entity, 0)
        target.previous = if found and type(was) == "number" and was ~= target.id then was else -1
        call("GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY", "h,i32,i32->i32", entity, 0, target.id)
        target.entity = entity
        shell_log("attached to the phone entity")
    end
    if target.entity ~= nil and elapsed >= next_shell_drawn then
        local gallery = page ~= nil and page.gallery == true
        local index = if gallery then (page.gallery_index or 0) else 0
        local count = if gallery then (page.gallery_count or 2) else 0
        local label = if gallery then (page.gallery_label or (if index == 1 then "Inside" else "Exterior")) else ""
        local note = if page ~= nil and type(page.rows) == "table" and type(page.rows[1]) == "table" and page.rows[1].kind == "note" then
            shell_row_height(page.rows[1], Kit.width(), page.sort == "sort", page.compact == true) else 0
        emit("pandamart:phone:painted", {
            sprites = Kit.count(), gallery = gallery, gallery_count = count,
            gallery_caption = if gallery then shell_gallery_caption(index, count, label, page.compact == true) else nil,
            hero_height = if page ~= nil then shell_hero_height(page.compact == true) else 0, note_height = note,
        })
        next_shell_drawn = elapsed + 0.2
    end
end

vise.on_unload(function()
    shell_release()
end)

vise.events.on(MODE, function(data: any)
    if type(data) == "table" and type(data.folder) == "boolean" then
        mode = data.folder
        shell_enabled = true
        if type(data.furniture) == "boolean" then furniture = data.furniture end
        if type(data.tabs) == "number" then
            local rows = {}
            for i, row in mart_rows do
                if math.floor(data.tabs / (2 ^ (i - 1))) % 2 == 1 then table.insert(rows, row) end
            end
            shell_rows.mart = rows
        end
        emit("pandamart:phone:shell", { action = "ready" })
        next_ask = elapsed + 5
    end
end)

vise.events.on(ACK, function(data: any)
    if type(data) == "table" and type(data.app) == "string" then
        acknowledged[data.app] = true
    end
end)

vise.events.on("pandamart:phone:shell:open", function(data: any)
    if shell_enabled and type(data) == "table" and type(data.app) == "string" and (data.app ~= "kea" or furniture) and shell_rows[data.app] ~= nil then
        shell_open(data.app)
    end
end)

vise.events.on("pandamart:phone:page", function(data: any)
    if shell_enabled and shell.app == data.app and type(data.rows) == "table" then page = data end
end)

vise.events.on("pandamart:phone:closed", function(data: any)
    if shell_enabled and shell.app == data.app then shell_close() end
end)

vise.events.on("pandamart:money:diagnostic", function(data: any)
    if type(data) ~= "table" then return end
    if type(vise.log) == "function" then
        vise.log("PandaMart money: account verification failed; reason=" .. tostring(data.reason) .. ", confirmed=" .. tostring(data.confirmed) .. ", wallet=" .. tostring(data.wallet) .. ", bank=" .. tostring(data.bank) .. ", accounts=" .. tostring(data.accounts))
    end
end)

local function register(app: any)
    local id = ids[app.key]
    if type(id) == "number" then
        return
    end
    local icon = STOCK_ICON
    local ok, key = pcall(vise.gameui.picture_load, app.file, app.picture)
    if ok and type(key) == "string" then
        icon = key
    elseif elapsed < 10 then
        return
    end
    local added, value = pcall(vise.gameui.phone.app_add, app.name, app.label, icon)
    if added and type(value) == "number" and value > 0 then
        ids[app.key] = value
        emit("pandamart:phone:" .. app.key .. ":ready", { id = value })
    end
end

vise.on_tick(function(dt: number)
    elapsed += dt
    if mode == nil or (not mode and not shell_enabled) then
        if elapsed >= next_ask then
            next_ask = elapsed + if mode == nil then 2 else 5
            emit(ASK, {})
        end
        return
    end
    if shell_enabled then
        if Input ~= nil then
            Input.poll(dt)
            local now = Input.device()
            if elapsed - last_device > 0.3 then set_device(now) end
        end
        local g = vise.gameui
        if type(g) == "table" and type(g.available) == "function" and g.available() and type(g.phone) == "table" then
            local ok, open = pcall(g.phone.is_open)
            if ok and open == false then shell_close() end
        end
        shell_input()
        if shell.app ~= nil or release_hold > 0 then shell_block_controls() end
        if shell.app == nil and release_hold > 0 and not shell_buttons_held() then
            release_hold = math.max(0, release_hold - dt)
            if release_hold == 0 then emit("pandamart:phone:controls", { held = false }) end
        end
        shell_draw(dt)
    end
    if not mode then return end
    for _, app in apps do
        if app.key == "kea" and not furniture then continue end
        if elapsed >= next_retry then register(app) end
        local id = ids[app.key]
        if type(id) == "number" then
            local ok, opened = pcall(vise.gameui.phone.app_poll, id)
            if ok and type(opened) == "number" and opened == id then
                shell_open(app.key)
            end
            if elapsed >= next_retry and not acknowledged[app.key] then
                emit("pandamart:phone:" .. app.key .. ":ready", { id = id })
            end
        end
    end
    if elapsed >= next_retry then next_retry = elapsed + 2 end
end)
