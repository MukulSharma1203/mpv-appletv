local mp=require "mp"
local utils=require "mp.utils"

local directory=(os.getenv("XDG_DATA_HOME")
    or os.getenv("HOME").."/.local/share")
    .."/mpv-appletv"

local database=directory.."/preferences.json"

utils.subprocess({
    args={"mkdir","-p",directory}
})

local properties={
    "sub-scale",
    "sub-font-size",
    "sub-pos",
    "sub-delay",
    "sub-visibility",
    "audio-delay",
    "speed"
}

local defaults={}
local active=nil
local loaded=false
local restoring=false

for _,prop in ipairs(properties) do
    defaults[prop]=mp.get_property_native(prop)
end

local function read()
    local file=io.open(database,"r")
    if not file then return {} end

    local content=file:read("*a")
    file:close()

    return utils.parse_json(content) or {}
end

local function write(data)
    local content=utils.format_json(data)
    if not content then return end

    local file=io.open(database..".tmp","w")

    if not file then
        mp.msg.error("Cannot save preferences")
        return
    end

    file:write(content)
    file:close()

    os.rename(database..".tmp",database)
end

local function folder()
    local path=mp.get_property("path")

    if not path or path:find("://",1,true) then
        return nil
    end

    if path:sub(1,1)~="/" then
        path=utils.join_path(
            mp.get_property("working-directory",""),
            path
        )
    end

    return utils.split_path(path)
end

local function selected(kind)
    local prop=kind=="sub" and "sid" or "aid"

    if mp.get_property(prop)=="no" then
        return {off=true}
    end

    for _,track in ipairs(
        mp.get_property_native("track-list",{})
    ) do
        if track.type==kind and track.selected then
            return {
                id=track.id,
                lang=track.lang or "",
                title=track.title or "",
                codec=track.codec or ""
            }
        end
    end
end

local function restore_track(kind,saved)
    if not saved then return end

    local prop=kind=="sub" and "sid" or "aid"

    if saved.off then
        mp.set_property(prop,"no")
        return
    end

    local best=nil
    local highest=0

    for _,track in ipairs(
        mp.get_property_native("track-list",{})
    ) do
        if track.type==kind then
            local score=0

            if saved.lang~=""
                and saved.lang==track.lang then
                score=score+100
            end

            if saved.title~=""
                and saved.title==track.title then
                score=score+60
            end

            if saved.codec==track.codec then
                score=score+10
            end

            if saved.id==track.id then
                score=score+5
            end

            if score>highest then
                highest=score
                best=track
            end
        end
    end

    if best and highest>=60 then
        mp.set_property(prop,tostring(best.id))
    elseif best and saved.lang=="" and saved.title==""
        and best.id==saved.id then
        mp.set_property(prop,tostring(best.id))
    end
end

local function save()
    if not loaded or restoring or not active then
        return
    end

    local data=read()
    local settings={}

    for _,prop in ipairs(properties) do
        settings[prop]=mp.get_property_native(prop)
    end

    settings.subtitle=selected("sub")
    settings.audio=selected("audio")

    data[active]=settings

    write(data)

    mp.msg.info("Preferences saved: "..active)
end

local timer=mp.add_timeout(0.3,save)
timer:kill()

local function changed()
    if not loaded or restoring then return end

    timer:kill()
    timer:resume()
end

mp.register_event("file-loaded",function()
    timer:kill()

    loaded=false
    restoring=true

    active=folder()

    if not active then
        restoring=false
        return
    end

    local data=read()
    local settings=data[active] or {}

    for _,prop in ipairs(properties) do
        local value=settings[prop]

        if value==nil then
            value=defaults[prop]
        end

        if value~=nil then
            mp.set_property_native(prop,value)
        end
    end

    restore_track("sub",settings.subtitle)
    restore_track("audio",settings.audio)

    restoring=false
    loaded=true

    mp.msg.info("Preferences loaded: "..active)
end)

for _,prop in ipairs(properties) do
    mp.observe_property(prop,"native",changed)
end

mp.observe_property("sid","native",changed)
mp.observe_property("aid","native",changed)

mp.add_hook("on_unload",50,function()
    timer:kill()
    save()
    loaded=false
end)

mp.register_event("shutdown",function()
    timer:kill()
    save()
end)

mp.msg.info("Persistence script initialized")