-- sec-notes: begin
o.window("^(sec-notes)$", { float = true, border_size = 1 })
-- The notes draw their own bar: no Omarchy titlebar on floating workspaces.
o.self_framed_apps = "(" .. o.self_framed_apps .. "|sec-notes)"
o.window({ class = "^(sec-notes)$", title = "^Sec Notes( — desbloquear)?$" }, { center = true })
o.window({ class = "^(sec-notes)$", title = "^(Escolha a pasta das notas)$" }, { center = true, size = { 800, 560 } })
-- sec-notes: end
