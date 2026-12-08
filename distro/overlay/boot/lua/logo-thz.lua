local drawer = require("drawer")

local thz_logo = {
	"\027[1;36m      /\\      \027[0m",
	"\027[1;36m     /  \\     \027[0m",
	"\027[1;36m    / /\\ \\    \027[0m",
	"\027[1;36m   / /  \\ \\   \027[0m",
	"\027[1;36m  / / THZ\\ \\  \027[0m",
	"\027[1;36m  \\ \\ BSD/ /  \027[0m",
	"\027[1;36m   \\ \\  / /   \027[0m",
	"\027[1;36m    \\ \\/ /    \027[0m",
	"\027[1;36m     \\  /     \027[0m",
	"\027[1;36m      \\/      \027[0m",
}

drawer.addLogo("thz", {
	requires_color = true,
	graphic = thz_logo,
	shift = {x = 4, y = 2},
})

return true
