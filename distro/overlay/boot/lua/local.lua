-- THZ-BSD Native Bootloader Brand & Logo (FreeBSD 15.1 Lua loader)
local drawer = require("drawer")

local thz_brand = {
    graphic = {
        "  _____ _   _ _____      ____  ____  ____  ",
        " |_   _| | | |__  /     | __ )/ ___||  _ \\ ",
        "   | | | |_| | / / _____|  _ \\\\___ \\| | | |",
        "   | | |  _  |/ /_|_____| |_) |___) | |_| |",
        "   |_| |_| |_/____|     |____/|____/|____/ ",
        "         THZ-BSD Native 15.1 (amd64)       ",
    },
    shift = { x = 2, y = 0 },
}

local thz_logo = {
    graphic = {
        "        .\x1b[36m----------\x1b[37m.        ",
        "      .\x1b[36m/  THZ-BSD  \\\x1b[37m.      ",
        "     / \x1b[36m_____________\x1b[37m \\     ",
        "    |  \x1b[36m[  CYBER  ]\x1b[37m  |    ",
        "    |  \x1b[36m[  DARK   ]\x1b[37m  |    ",
        "     \\ \x1b[36m=============\x1b[37m /     ",
        "      `\x1b[36m\\\x1b[37m___________\x1b[36m/\x1b[37m'      ",
        "    FreeBSD 15.1 + Linux   ",
    },
    requires_color = false,
    shift = { x = 44, y = 4 },
}

if drawer and drawer.addBrand then
    drawer.addBrand("thz", thz_brand)
end
if drawer and drawer.addLogo then
    drawer.addLogo("thz", thz_logo)
end
