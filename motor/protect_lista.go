package main

// Qué cambia cada protección.
type regVal struct {
	Root, Path, Name string
	Val              any // int = DWORD, string = SZ
}
type prot struct {
	id, title, desc, note string
	regs                  []regVal
	svcs, tasks, exes     []string
	fwSvc                 string
}

const (
	wPol = `SOFTWARE\Policies\Microsoft\Windows\`
	cv   = `Software\Microsoft\Windows\CurrentVersion\`
	env  = `SYSTEM\CurrentControlSet\Control\Session Manager\Environment`
)

var prots = []prot{
	{id: "win", title: "Telemetría de Windows", desc: "Para el servicio de datos de diagnóstico y le corta la salida a internet, a él y a los programas que los preparan.",
		note: "En Windows Home y Pro, Microsoft no permite bajar del nivel de datos «obligatorios»; por eso además se bloquea el servicio.",
		regs: []regVal{{"HKLM", wPol + "DataCollection", "AllowTelemetry", 0}, {"HKLM", wPol + "DataCollection", "DoNotShowFeedbackNotifications", 1},
			{"HKLM", wPol + "AppCompat", "AITEnable", 0}, {"HKLM", wPol + "AppCompat", "DisableInventory", 1}, {"HKLM", `SOFTWARE\Policies\Microsoft\SQMClient\Windows`, "CEIPEnable", 0}},
		svcs: []string{"DiagTrack", "dmwappushservice"}, exes: []string{"CompatTelRunner.exe", "DeviceCensus.exe", "wsqmcons.exe"}, fwSvc: "DiagTrack"},
	{id: "tasks", title: "Tareas programadas de diagnóstico", desc: "Desactiva las tareas que recopilan datos de uso y compatibilidad en segundo plano.",
		tasks: []string{`\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser`, `\Microsoft\Windows\Application Experience\ProgramDataUpdater`,
			`\Microsoft\Windows\Customer Experience Improvement Program\Consolidator`, `\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip`,
			`\Microsoft\Windows\Feedback\Siuf\DmClient`, `\Microsoft\Windows\Feedback\Siuf\DmClientOnScenarioDownload`}},
	{id: "ads", title: "Publicidad y personalización", desc: "Apaga el identificador de publicidad, las sugerencias basadas en diagnósticos, el historial de actividad y el envío de lo que escribes.",
		regs: []regVal{{"HKLM", wPol + "AdvertisingInfo", "DisabledByGroupPolicy", 1}, {"HKCU", cv + "AdvertisingInfo", "Enabled", 0},
			{"HKCU", `Software\Policies\Microsoft\Windows\CloudContent`, "DisableTailoredExperiencesWithDiagnosticData", 1}, {"HKLM", wPol + "System", "PublishUserActivities", 0},
			{"HKLM", wPol + "System", "UploadUserActivities", 0}, {"HKCU", `Software\Microsoft\Siuf\Rules`, "NumberOfSIUFInPeriod", 0},
			{"HKCU", `Software\Microsoft\InputPersonalization`, "RestrictImplicitTextCollection", 1}, {"HKCU", `Software\Microsoft\InputPersonalization`, "RestrictImplicitInkCollection", 1}}},
	{id: "wer", title: "Informes de errores", desc: "Windows deja de enviar a Microsoft los informes de programas que fallan.",
		regs: []regVal{{"HKLM", wPol + "Windows Error Reporting", "Disabled", 1}}, tasks: []string{`\Microsoft\Windows\Windows Error Reporting\QueueReporting`}},
	{id: "browsers", title: "Informes de los navegadores", desc: "Apaga el envío de datos de uso de Edge, Chrome y Firefox.",
		note: "Los navegadores mostrarán «Gestionado por tu organización». Reinícialos para que se aplique.",
		regs: []regVal{{"HKLM", `SOFTWARE\Policies\Microsoft\Edge`, "DiagnosticData", 0}, {"HKLM", `SOFTWARE\Policies\Microsoft\Edge`, "PersonalizationReportingEnabled", 0},
			{"HKLM", `SOFTWARE\Policies\Microsoft\Edge`, "UserFeedbackAllowed", 0}, {"HKLM", `SOFTWARE\Policies\Google\Chrome`, "MetricsReportingEnabled", 0},
			{"HKLM", `SOFTWARE\Policies\Mozilla\Firefox`, "DisableTelemetry", 1}}},
	{id: "dns", title: "Que los navegadores usen el DNS de Windows", desc: "Edge, Chrome y Firefox suelen resolver los dominios por su cuenta y se saltan los bloqueos. Con esto se ven y se bloquean sus dominios.",
		note: "Desactiva el DNS cifrado propio del navegador: salvo que cifres el DNS en Windows, tu operadora podrá ver los dominios que visitas. Reinicia los navegadores.",
		regs: []regVal{{"HKLM", `SOFTWARE\Policies\Google\Chrome`, "BuiltInDnsClientEnabled", 0}, {"HKLM", `SOFTWARE\Policies\Google\Chrome`, "DnsOverHttpsMode", "off"},
			{"HKLM", `SOFTWARE\Policies\Microsoft\Edge`, "BuiltInDnsClientEnabled", 0}, {"HKLM", `SOFTWARE\Policies\Microsoft\Edge`, "DnsOverHttpsMode", "off"},
			{"HKLM", `SOFTWARE\Policies\Mozilla\Firefox\DNSOverHTTPS`, "Enabled", 0}, {"HKLM", `SOFTWARE\Policies\Mozilla\Firefox\DNSOverHTTPS`, "Locked", 1}}},
	{id: "dev", title: "Office y herramientas de desarrollo", desc: "Apaga la telemetría de Office, PowerShell y .NET.",
		regs: []regVal{{"HKCU", `Software\Policies\Microsoft\office\common\clienttelemetry`, "SendTelemetry", 3}, {"HKLM", env, "POWERSHELL_TELEMETRY_OPTOUT", "1"}, {"HKLM", env, "DOTNET_CLI_TELEMETRY_OPTOUT", "1"}}},
}

func protectList() (l []ProtInfo) {
	for _, p := range prots {
		i := ProtInfo{ID: p.id, Title: p.title, Desc: p.desc, Note: p.note}
		for _, s := range p.svcs {
			i.Details = append(i.Details, trf("Servicio %s: desactivado", s))
		}
		for _, s := range p.tasks {
			i.Details = append(i.Details, trf("Tarea %s: desactivada", s))
		}
		if p.fwSvc != "" {
			i.Details = append(i.Details, trf("Firewall: servicio %s sin salida", p.fwSvc))
		}
		for _, s := range p.exes {
			i.Details = append(i.Details, trf("Firewall: %s sin salida", s))
		}
		for _, r := range p.regs {
			i.Details = append(i.Details, trf("Registro %s\\%s\\%s = %v", r.Root, r.Path, r.Name, r.Val))
		}
		l = append(l, i)
	}
	return
}
