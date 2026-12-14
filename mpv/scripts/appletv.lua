local mp = require 'mp'
local assdraw = require 'mp.assdraw'
local utils = require 'mp.utils'

local overlay = mp.create_osd_overlay("ass-events")
local opacity = 0
local target = 0
local menu = nil
local hits = {}
local W,H = 1280,720
local scale = 1
local scroll = 0
local thumb = {}
local thumb_active = false
local last_thumb = -1
local last_x = -1
local last_y = -1

local resumes=utils.parse_json(os.getenv("APPLETV_RESUMES") or "[]") or {}
local managed=os.getenv("APPLETV_RESUMES")~=nil
local next_opacity=0
local loaded=false
local function next_visible()
    local duration=mp.get_property_number("duration",0)
    local pos=mp.get_property_number("time-pos",0)
    local index=mp.get_property_number("playlist-pos",-1)
    return managed and loaded and index>=0
        and index+1<mp.get_property_number("playlist-count",0)
        and duration>0 and pos>0 and duration-pos<=180
        and duration-pos>=0 and not menu
end

local function save_history(completed)
    if not managed or not loaded then return end
    local index=mp.get_property_number("playlist-pos",-1)
    local duration=mp.get_property_number("duration",0)
    local pos=mp.get_property_number("time-pos",0)
    if index>=0 and duration>0 then
        mp.commandv("script-message","appletv-history",tostring(index),
            tostring(completed and duration or pos),tostring(duration))
    end
end

mp.register_script_message("thumbfast-info",function(json)
    thumb=utils.parse_json(json) or {}
end)

local function clear_thumb()
    if thumb_active then
        mp.commandv("script-message-to","thumbfast","clear")
        thumb_active=false
        last_thumb=-1
    end
end

local function timefmt(t)
    t=math.max(0,math.floor(t or 0))
    local h=math.floor(t/3600)
    local m=math.floor(t/60)%60
    local s=t%60

    if h>0 then
        return string.format("%d:%02d:%02d",h,m,s)
    end

    return string.format("%02d:%02d",m,s)
end

local function esc(s)
    return tostring(s or "")
        :gsub("\\","/")
        :gsub("{","(")
        :gsub("}",")")
        :gsub("\n"," ")
end

local function clean_title(title)
    title=title:gsub("%.[mM][kK][vV]$","")
    title=title:gsub("%.[mM][pP]4$","")
    title=title:gsub("%.[aA][vV][iI]$","")
    title=title:gsub("%.[wW][eE][bB][mM]$","")

    local name,episode=title:match(
        "^(.-)[%.%s]+([Ss]%d+[Ee]%d+)")

    if name and episode then
        return name:gsub("%."," ").." — "..episode:upper()
    end

    title=title:gsub("[%.%s]+%d%d%d%d[pP].*$","")
    title=title:gsub("[%.%s]+720[pP].*$","")
    title=title:gsub("[%.%s]+480[pP].*$","")
    title=title:gsub("[%.%s]+[Ww][Ee][Bb].*$","")
    title=title:gsub("%."," ")

    return title
end

local function shorten(s,n)
    local count=0

    for p in s:gmatch("()[^\128-\191]") do
        count=count+1

        if count>n then
            return s:sub(1,p-1).."…"
        end
    end

    return s
end

local function render()
    local w,h=mp.get_osd_size()

    if not w or w==0 or h==0 then
        clear_thumb()
        return
    end

    scale=math.min(h/720,w/1000)
    W,H=w/scale,h/scale

    overlay.res_x=math.floor(W)
    overlay.res_y=math.floor(H)
    hits={}

    if opacity<0.01 and next_opacity<0.01 then
        overlay:remove()
        clear_thumb()
        return
    end

    local a=assdraw.ass_new()
    local mx,my=mp.get_mouse_pos()

    mx,my=(mx or -1)/scale,(my or -1)/scale

    local draw_opacity=opacity

    local function alpha(v)
        return string.format("%02X",
            math.floor(255-(255-v)*draw_opacity))
    end

    local function rect(x,y,x2,y2,r,color,trans)
        if x2<=x or y2<=y then return end

        a:new_event()

        a:append(string.format(
            "{\\an7\\pos(0,0)\\bord0\\shad0\\1c&H%s&\\1a&H%s&}",
            color,alpha(trans or 0)))

        a:draw_start()

        if r>0 then
            a:round_rect_cw(x,y,x2,y2,
                math.min(r,(x2-x)/2,(y2-y)/2))
        else
            a:rect_cw(x,y,x2,y2)
        end

        a:draw_stop()
    end

    local function text(x,y,size,str,color,bold,align,clip)
        a:new_event()

        local clipping=""

        if clip then
            clipping=string.format("\\clip(%d,%d,%d,%d)",
                math.floor(clip[1]),
                math.floor(clip[2]),
                math.floor(clip[3]),
                math.floor(clip[4]))
        end

        a:append(string.format(
            "{\\an%d\\pos(%.2f,%.2f)\\fnInter\\fs%d\\bord0\\shad0\\b%d\\1c&H%s&\\1a&H%s&%s}%s",
            align or 7,x,y,size,bold and 1 or 0,
            color or "FFFFFF",alpha(0),clipping,esc(str)))
    end

    local function hit(x,y,x2,y2,fn)
        hits[#hits+1]={x,y,x2,y2,fn}
    end

    local function button(x,y,width,label,fn,active,height)
        height=height or 34

        local hover=mx>=x and mx<=x+width
            and my>=y and my<=y+height

        if hover or active then
            rect(x,y,x+width,y+height,8,
                "FFFFFF",active and 0 or 210)
        end

        text(x+width/2,y+height/2,17,label,
            active and "202020" or "FFFFFF",true,5)

        hit(x,y,x+width,y+height,fn)
    end

    local function toggle(m)
        if menu==m then
            menu=nil
        else
            menu=m
        end

        scroll=0
        clear_thumb()
    end

    local function panel(x,y,width,height,heading)
        rect(x,y,x+width,y+height,14,"303030",18)
        text(x+16,y+13,13,heading,"CCCCCC",true)
    end

    local function adjust(prop,amount,min,max)
        local v=mp.get_property_number(prop,0)
        v=math.max(min,math.min(max,v+amount))
        mp.set_property_number(prop,v)
    end

    local function setting_row(x,y,width,label,value,minus,plus)
        text(x+14,y+17,16,label,"FFFFFF",false,4)

        button(x+width-174,y,34,"−",minus)

        text(x+width-100,y+17,15,value,
            "FFFFFF",true,5)

        button(x+width-46,y,34,"+",plus)
    end

    local left=48
    local right=W-48

    local title=clean_title(
        mp.get_property("media-title","Video"))

    local duration=mp.get_property_number("duration",0)
    local pos=mp.get_property_number("time-pos",0)
    local speed=mp.get_property_number("speed",1)

    local progress=duration>0
        and math.max(0,math.min(1,pos/duration)) or 0

    for i=0,59 do
        local y=H-300+i*5

        rect(0,y,W,y+5,0,"000000",
            255-math.floor(215*(i/59)^1.6))
    end

    local title_end=right-270
    local maxchars=math.max(8,
        math.floor((title_end-left)/15))

    title=shorten(title,maxchars)

    text(left,H-153,26,title,"FFFFFF",true,7,
        {left,H-160,title_end,H-115})

    button(right-254,H-155,70,
        string.format("%gx",speed),
        function()
            toggle("speed")
        end,menu=="speed")

    button(right-176,H-155,48,"CC",
        function()
            if menu=="subsettings" then
                menu=nil
            else
                toggle("sub")
            end
        end,menu=="sub" or menu=="subsettings")

    button(right-120,H-155,68,"Audio",
        function()
            toggle("audio")
        end,menu=="audio")

    button(right-44,H-155,44,"⛶",
        function()
            mp.command("cycle fullscreen")
        end)

    local sy=H-104

    local barhover=opacity>0.1 and not menu
        and mx>=left and mx<=right
        and my>=sy-15 and my<=sy+18

    local thickness=barhover and 7 or 4

    rect(left,sy,right,sy+thickness,
        3,"FFFFFF",185)

    rect(left,sy,left+(right-left)*progress,
        sy+thickness,3,"FFFFFF",0)

    local px=left+(right-left)*progress

    rect(px-5,sy-3,px+5,sy+thickness+3,
        5,"FFFFFF",0)

    if barhover and duration>0 then
        local p=math.max(0,math.min(1,
            (mx-left)/(right-left)))

        local hover_time=p*duration

        local tx=math.max(left+40,
            math.min(right-40,mx))

        rect(tx-40,sy-42,tx+40,sy-12,
            8,"202020",15)

        text(tx,sy-27,14,timefmt(hover_time),
            "FFFFFF",true,5)

        if thumb.available and not thumb.disabled
            and thumb.width and thumb.height then

            local tw=thumb.width
            local th=thumb.height

            local bx=math.floor(math.max(left*scale,
                math.min(right*scale-tw,mx*scale-tw/2)))

            local by=math.floor((sy-52)*scale-th)
            by=math.max(0,by)

            rect(
                bx/scale-4,
                by/scale-4,
                (bx+tw)/scale+4,
                (by+th)/scale+4,
                7,"151515",0)

            if math.abs(hover_time-last_thumb)>0.15
                or bx~=last_x or by~=last_y
                or not thumb_active then

                mp.commandv(
                    "script-message-to",
                    "thumbfast",
                    "thumb",
                    tostring(hover_time),
                    tostring(bx),
                    tostring(by))

                last_thumb=hover_time
                last_x=bx
                last_y=by
                thumb_active=true
            end
        else
            clear_thumb()
        end
    else
        clear_thumb()
    end

    hit(left,sy-15,right,sy+18,function()
        local mousex=mp.get_mouse_pos()

        local p=math.max(0,math.min(1,
            (mousex/scale-left)/(right-left)))

        mp.commandv("seek",p*100,
            "absolute-percent","exact")
    end)

    text(left,sy+14,14,timefmt(pos),"DDDDDD")

    text(right,sy+14,14,
        "-"..timefmt(duration-pos),
        "DDDDDD",false,9)

    button(left,H-52,64,"Info",
        function()
            toggle("info")
        end,menu=="info")

    button(left+74,H-52,100,"Chapters",
        function()
            toggle("chapters")
        end,menu=="chapters")

    if menu=="sub" or menu=="audio"
        or menu=="chapters" then

        local items={}
        local heading=""

        if menu=="chapters" then
            heading="CHAPTERS"

            for i,c in ipairs(
                mp.get_property_native("chapter-list",{})) do

                local index=i-1

                items[#items+1]={
                    name=c.title or ("Chapter "..i),
                    selected=mp.get_property_number("chapter")==index,
                    action=function()
                        mp.set_property_number("chapter",index)
                    end
                }
            end
        else
            local kind=menu

            heading=kind=="sub"
                and "SUBTITLES" or "AUDIO TRACKS"

            if kind=="sub" then
                items[#items+1]={
                    name="Off",
                    selected=mp.get_property("sid")=="no",
                    action=function()
                        mp.set_property("sid","no")
                    end
                }
            end

            for _,t in ipairs(
                mp.get_property_native("track-list",{})) do

                if t.type==kind then
                    local id=t.id

                    local name=t.title or t.lang
                        or ("Track "..id)

                    if t.lang and t.title then
                        name=name.." ("..t.lang..")"
                    end

                    items[#items+1]={
                        name=name,
                        selected=t.selected,
                        action=function()
                            mp.set_property(
                                kind=="sub" and "sid" or "aid",
                                tostring(id))
                        end
                    }
                end
            end
        end

        local mw=290
        local x=right-mw
        local count=math.min(#items,10)

        scroll=math.max(0,
            math.min(scroll,#items-count))

        local mh=56+math.max(count,1)*32

        if #items>count then
            mh=mh+34
        end

        local y=H-175-mh

        panel(x,y,mw,mh,heading)

        if menu=="sub" then
            button(x+mw-44,y+5,36,"⚙",
                function()
                    menu="subsettings"
                end,false,32)
        end

        if count==0 then
            text(x+15,y+48,16,
                "Nothing available","CCCCCC")
        end

        for i=1,count do
            local item=items[i+scroll]
            local ry=y+44+(i-1)*32

            local hover=mx>=x+5 and mx<=x+mw-5
                and my>=ry and my<=ry+30

            if item.selected or hover then
                rect(x+5,ry,x+mw-5,ry+30,7,
                    "FFFFFF",item.selected and 0 or 210)
            end

            local color=item.selected
                and "202020" or "FFFFFF"

            text(x+15,ry+6,16,
                shorten(item.name,25),color,
                item.selected,7,
                {x+10,ry,x+mw-35,ry+30})

            if item.selected then
                text(x+mw-15,ry+6,16,
                    "✓",color,true,9)
            end

            hit(x+5,ry,x+mw-5,ry+30,function()
                item.action()

                if menu=="chapters" then
                    menu=nil
                end
            end)
        end

        if #items>count then
            button(x+8,y+mh-38,45,"↑",function()
                scroll=math.max(0,scroll-1)
            end)

            text(x+mw/2,y+mh-21,13,
                (scroll+1).."–"..(scroll+count)
                .." / "..#items,"CCCCCC",false,5)

            button(x+mw-53,y+mh-38,45,"↓",function()
                scroll=math.min(#items-count,scroll+1)
            end)
        end
    end

    if menu=="subsettings" then
        local sw=350
        local sx=right-sw
        local sh=242
        local sy=H-175-sh

        panel(sx,sy,sw,sh,"SUBTITLE SETTINGS")

        button(sx+sw-45,sy+4,36,"←",
            function()
                menu="sub"
            end,false,32)

        setting_row(sx,sy+42,sw,"Size",
            string.format("%.1fx",
                mp.get_property_number("sub-scale",1)),

            function()
                adjust("sub-scale",-0.1,0.2,5)
            end,

            function()
                adjust("sub-scale",0.1,0.2,5)
            end)

        setting_row(sx,sy+82,sw,"Position",
            string.format("%.0f%%",
                mp.get_property_number("sub-pos",100)),

            function()
                adjust("sub-pos",-2,0,100)
            end,

            function()
                adjust("sub-pos",2,0,100)
            end)

        setting_row(sx,sy+122,sw,"Delay",
            string.format("%.1fs",
                mp.get_property_number("sub-delay",0)),

            function()
                adjust("sub-delay",-0.1,-60,60)
            end,

            function()
                adjust("sub-delay",0.1,-60,60)
            end)

        local subvisible=mp.get_property_bool(
            "sub-visibility",true)

        button(sx+12,sy+162,sw-24,
            subvisible and "Hide Subtitles"
                or "Show Subtitles",

            function()
                mp.command("cycle sub-visibility")
            end)

        button(sx+12,sy+200,sw-24,
            "Reset Settings",

            function()
                mp.set_property_number("sub-scale",1)
                mp.set_property_number("sub-pos",100)
                mp.set_property_number("sub-delay",0)
                mp.set_property_bool("sub-visibility",true)
            end)
    end

    if menu=="speed" then
        local speeds={
            0.25,0.5,0.75,1,1.25,
            1.5,1.75,2,2.5,3
        }

        local sw=250
        local sh=48+#speeds*34+44
        local sx=right-sw
        local sy=H-175-sh

        panel(sx,sy,sw,sh,"PLAYBACK SPEED")

        local current=mp.get_property_number("speed",1)

        for i,s in ipairs(speeds) do
            local value=s
            local label=string.format("%gx",value)

            if value==1 then
                label="1x (Normal)"
            end

            button(sx+6,sy+36+(i-1)*34,
                sw-12,label,

                function()
                    mp.set_property_number("speed",value)
                    menu=nil
                end,

                math.abs(current-value)<0.001,32)
        end

        local ry=sy+40+#speeds*34

        button(sx+10,ry,38,"−",function()
            adjust("speed",-0.05,0.1,5)
        end)

        text(sx+sw/2,ry+17,16,
            string.format("%.2fx",current),
            "FFFFFF",true,5)

        button(sx+sw-48,ry,38,"+",function()
            adjust("speed",0.05,0.1,5)
        end)
    end

    if menu=="info" then
        local y=H-310

        rect(left,y,right,y+137,14,"252525",30)

        local fulltitle=clean_title(
            mp.get_property("media-title","Video"))

        text(left+20,y+16,23,
            shorten(fulltitle,math.floor((right-left-40)/14)),
            "FFFFFF",true,7,
            {left+20,y,right-20,y+45})

        local codec=mp.get_property("video-codec","")
        local width=mp.get_property_number("width",0)
        local height=mp.get_property_number("height",0)
        local fps=mp.get_property_number("container-fps",0)

        text(left+20,y+51,16,
            string.format("%dx%d   •   %.2f FPS   •   %s",
                width,height,fps,codec),"DDDDDD")

        text(left+20,y+80,15,
            "Duration: "..timefmt(duration),"DDDDDD")

        text(left+20,y+107,14,
            "Playback Speed: "..speed.."x","DDDDDD")

        button(right-180,y+88,160,
            "From Beginning",

            function()
                mp.commandv("seek",0,"absolute")
                menu=nil
            end)
    end
    if opacity<=0.1 then
        hits={}
        clear_thumb()
    end

    if next_opacity>0.01 then
        draw_opacity=next_opacity
        local nx=W-48-158
        local ny=H-205
        rect(nx,ny,nx+158,ny+38,9,"FFFFFF",0)
        text(nx+79,ny+19,16,"Next Episode  ▶","202020",true,5)
        if next_visible() and next_opacity>0.1 then
            hit(nx,ny,nx+158,ny+38,function()
                save_history(true)
                clear_thumb()
                loaded=false
                next_opacity=0
                mp.commandv("playlist-next","force")
            end)
        end
        draw_opacity=opacity
    end
    overlay.data=a.text
    overlay:update()
end

local hide_timer=mp.add_timeout(3,function()
    if not menu and not mp.get_property_bool("pause",false) then
        target=0
        clear_thumb()
    end
end)

hide_timer:kill()

local function show()
    target=1
    hide_timer:kill()
    hide_timer:resume()
end

mp.add_periodic_timer(0.033,function()
    local previous=opacity

    if math.abs(opacity-target)>0.01 then
        opacity=opacity+(target-opacity)*0.22
    else
        opacity=target
    end

    local old_next=next_opacity
    local desired=next_visible() and 1 or 0
    next_opacity=next_opacity+(desired-next_opacity)*0.055
    if math.abs(next_opacity-desired)<0.01 then next_opacity=desired end
    if opacity>0 or previous>0 or next_opacity>0 or old_next>0 or #hits>0 then
        render()
    end
end)

mp.add_forced_key_binding(
    "MOUSE_MOVE","appletv-move",function()
        show()
    end)

mp.add_forced_key_binding(
    "MBTN_LEFT","appletv-click",function()

        local x,y=mp.get_mouse_pos()

        x,y=(x or -1)/scale,(y or -1)/scale

        if opacity>0.1 or next_opacity>0.1 then
            for i=#hits,1,-1 do
                local b=hits[i]

                if x>=b[1] and x<=b[3]
                    and y>=b[2] and y<=b[4] then

                    b[5]()
                    show()
                    return
                end
            end
        end

        if menu then
            menu=nil
        else
            mp.command("cycle pause")
        end

        show()
    end)

mp.add_forced_key_binding(
    "MBTN_RIGHT","appletv-menu",function()

        if menu then
            menu=nil
        else
            menu="sub"
        end

        scroll=0
        show()
    end)

local function change_volume(amount)
    mp.commandv("add","volume",amount)

    local volume=mp.get_property_number("volume",100)

    mp.osd_message(
        string.format("Volume: %.0f%%",volume),1)
end

mp.add_forced_key_binding(
    "WHEEL_UP","appletv-wheel-up",function()

        if menu=="sub" or menu=="audio"
            or menu=="chapters" then

            scroll=math.max(0,scroll-1)
        else
            change_volume(5)
        end

        show()
    end)

mp.add_forced_key_binding(
    "WHEEL_DOWN","appletv-wheel-down",function()

        if menu=="sub" or menu=="audio"
            or menu=="chapters" then

            scroll=scroll+1
        else
            change_volume(-5)
        end

        show()
    end)

mp.add_key_binding("TAB","appletv-toggle",function()
    if target==1 then
        menu=nil
        target=0
        clear_thumb()
    else
        show()
    end
end)

mp.add_forced_key_binding(
    "MOUSE_LEAVE","appletv-leave",function()
        clear_thumb()

        if not menu and not mp.get_property_bool("pause",false) then
            target=0
        end
    end)

mp.observe_property("pause","bool",function()
    show()
end)

mp.register_event("file-loaded",function()
    menu=nil
    scroll=0
    next_opacity=0
    loaded=true
    if managed then
        local index=mp.get_property_number("playlist-pos",-1)
        local resume=resumes[index+1] or 0
        if resume>0 then mp.commandv("seek",resume,"absolute","exact") end
    end
    clear_thumb()
    show()
end)

mp.register_event("end-file",function()
    menu=nil
    target=0
    loaded=false
    next_opacity=0
    hits={}
    overlay:remove()
    clear_thumb()
end)

mp.add_periodic_timer(1,function() save_history(false) end)
mp.register_event("shutdown",function() save_history(false) end)