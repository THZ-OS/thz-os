local drawer = require("drawer")

local thz_brand = {
	"\027[1;36m _____ _   _ _____     ____  ____  ____  \027[0m",
	"\027[1;36m|_   _| | | |__  /    | __ )/ ___||  _ \\ \027[0m",
	"\027[1;36m  | | | |_| | / /_____|  _ \\\\___ \\| | | |\027[0m",
	"\027[1;36m  | | |  _  |/ /______| |_) |___) | |_| |\027[0m",
	"\027[1;36m  |_| |_| |_/____|    |____/|____/|____/ \027[0m",
	"\027[0;36m        NATIVE FREEBSD 15.1  •  CYBER DARK\027[0m",
}

drawer.addBrand("thz", {
	graphic = thz_brand,
	shift = {x = 2, y = 0},
})

return true
