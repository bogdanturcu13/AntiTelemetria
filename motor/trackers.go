package main

import "strings"

// Clasificación por sufijo de dominio: "sufijo|categoría|empresa".
// tele = telemetría y diagnóstico, ads = publicidad, ana = analítica y seguimiento.
const trackerTable = `
vortex.data.microsoft.com|tele|Microsoft
vortex-win.data.microsoft.com|tele|Microsoft
events.data.microsoft.com|tele|Microsoft
settings-win.data.microsoft.com|tele|Microsoft
telemetry.microsoft.com|tele|Microsoft
telecommand.telemetry.microsoft.com|tele|Microsoft
watson.microsoft.com|tele|Microsoft
watson.telemetry.microsoft.com|tele|Microsoft
sqm.microsoft.com|tele|Microsoft
feedback.windows.com|tele|Microsoft
diagnostics.office.com|tele|Microsoft
nexusrules.officeapps.live.com|tele|Microsoft
nexus.officeapps.live.com|tele|Microsoft
telemetry.visualstudio.com|tele|Microsoft
dc.services.visualstudio.com|tele|Microsoft
dc.applicationinsights.azure.com|tele|Microsoft
browser.events.data.msn.com|tele|Microsoft
clarity.ms|ana|Microsoft
bat.bing.com|ads|Microsoft
ads.msn.com|ads|Microsoft
arc.msn.com|ads|Microsoft
ris.api.iris.microsoft.com|ads|Microsoft
google-analytics.com|ana|Google
analytics.google.com|ana|Google
googletagmanager.com|ana|Google
app-measurement.com|ana|Google
firebaselogging-pa.googleapis.com|tele|Google
firebase-settings.crashlytics.com|tele|Google
crashlytics.com|tele|Google
crashlyticsreports-pa.googleapis.com|tele|Google
doubleclick.net|ads|Google
googleadservices.com|ads|Google
googlesyndication.com|ads|Google
adservice.google.com|ads|Google
incoming.telemetry.mozilla.org|tele|Mozilla
telemetry.mozilla.org|tele|Mozilla
telemetry.nvidia.com|tele|NVIDIA
events.gfe.nvidia.com|tele|NVIDIA
events.telemetry.data.nvidia.com|tele|NVIDIA
metrics.icloud.com|tele|Apple
metrics.apple.com|tele|Apple
xp.apple.com|tele|Apple
iadsdk.apple.com|ads|Apple
device-metrics-us.amazon.com|tele|Amazon
device-metrics-us-2.amazon.com|tele|Amazon
amazon-adsystem.com|ads|Amazon
graph.instagram.com|ana|Meta
pixel.facebook.com|ana|Meta
an.facebook.com|ads|Meta
analytics.tiktok.com|ana|TikTok
ads.tiktok.com|ads|TikTok
log.byteoversea.com|tele|TikTok
analytics.twitter.com|ana|X
ads-twitter.com|ads|X
ads.linkedin.com|ads|LinkedIn
px.ads.linkedin.com|ads|LinkedIn
snowplow.trx.gitkraken.com|tele|GitKraken
collector.github.com|tele|GitHub
telemetry.spotify.com|tele|Spotify
log.spotify.com|tele|Spotify
analytics.spotify.com|ana|Spotify
science.discord.com|tele|Discord
telemetry.malwarebytes.com|tele|Malwarebytes
samsungads.com|ads|Samsung
samsungacr.com|tele|Samsung
log-config.samsungacr.com|tele|Samsung
smetrics.samsung.com|ana|Samsung
lgsmartad.com|ads|LG
lgtvsdp.com|tele|LG
tracking.miui.com|tele|Xiaomi
data.mistat.xiaomi.com|tele|Xiaomi
sdkconfig.ad.xiaomi.com|ads|Xiaomi
metrics.data.hicloud.com|tele|Huawei
logs.roku.com|tele|Roku
scribe.logs.roku.com|tele|Roku
sentry.io|tele|Sentry
ingest.sentry.io|tele|Sentry
bugsnag.com|tele|Bugsnag
browser-intake-datadoghq.com|tele|Datadog
browser-intake-datadoghq.eu|tele|Datadog
nr-data.net|tele|New Relic
newrelic.com|tele|New Relic
hotjar.com|ana|Hotjar
hotjar.io|ana|Hotjar
mixpanel.com|ana|Mixpanel
mxpnl.com|ana|Mixpanel
segment.io|ana|Segment
segment.com|ana|Segment
amplitude.com|ana|Amplitude
adjust.com|ana|Adjust
adjust.io|ana|Adjust
appsflyer.com|ana|AppsFlyer
appsflyersdk.com|ana|AppsFlyer
branch.io|ana|Branch
kochava.com|ana|Kochava
singular.net|ana|Singular
braze.com|ana|Braze
statsigapi.net|ana|Statsig
posthog.com|ana|PostHog
fullstory.com|ana|FullStory
mouseflow.com|ana|Mouseflow
crazyegg.com|ana|Crazy Egg
optimizely.com|ana|Optimizely
omtrdc.net|ana|Adobe
demdex.net|ana|Adobe
2o7.net|ana|Adobe
scorecardresearch.com|ana|Comscore
quantserve.com|ana|Quantcast
chartbeat.net|ana|Chartbeat
criteo.com|ads|Criteo
criteo.net|ads|Criteo
taboola.com|ads|Taboola
outbrain.com|ads|Outbrain
adnxs.com|ads|Xandr
rubiconproject.com|ads|Magnite
pubmatic.com|ads|PubMatic
openx.net|ads|OpenX
casalemedia.com|ads|Index Exchange
adsrvr.org|ads|The Trade Desk
bidswitch.net|ads|BidSwitch
smartadserver.com|ads|Equativ
adform.net|ads|Adform
teads.tv|ads|Teads
moatads.com|ads|Moat
applovin.com|ads|AppLovin
applvn.com|ads|AppLovin
unityads.unity3d.com|ads|Unity
inmobi.com|ads|InMobi
vungle.com|ads|Vungle
chartboost.com|ads|Chartboost
supersonicads.com|ads|ironSource`

type trk struct{ cat, owner string }

var trackers = func() map[string]trk {
	m := map[string]trk{}
	for _, l := range strings.Split(strings.TrimSpace(trackerTable), "\n") {
		p := strings.Split(l, "|")
		m[p[0]] = trk{p[1], p[2]}
	}
	return m
}()

func classify(d string) (cat, owner string) {
	for s := d; s != ""; {
		if t, ok := trackers[s]; ok {
			return t.cat, t.owner
		}
		i := strings.IndexByte(s, '.')
		if i < 0 {
			break
		}
		s = s[i+1:]
	}
	return "", ""
}

// Nombres exactos para el archivo hosts, que no admite comodines. Sin dominios
// de Microsoft: Defender trata esos cambios como un secuestro del archivo.
var hostsTrackers = strings.Fields(`
google-analytics.com www.google-analytics.com ssl.google-analytics.com region1.google-analytics.com analytics.google.com
app-measurement.com firebaselogging-pa.googleapis.com
stats.g.doubleclick.net ad.doubleclick.net securepubads.g.doubleclick.net googleads.g.doubleclick.net
googleadservices.com www.googleadservices.com pagead2.googlesyndication.com tpc.googlesyndication.com
incoming.telemetry.mozilla.org
telemetry.nvidia.com events.gfe.nvidia.com events.telemetry.data.nvidia.com
metrics.icloud.com metrics.apple.com
amazon-adsystem.com c.amazon-adsystem.com aax.amazon-adsystem.com
pixel.facebook.com an.facebook.com analytics.tiktok.com ads.tiktok.com
analytics.twitter.com static.ads-twitter.com px.ads.linkedin.com
collector.github.com telemetry.malwarebytes.com
static.hotjar.com script.hotjar.com vars.hotjar.com
api.mixpanel.com api-js.mixpanel.com cdn.mxpnl.com api.segment.io cdn.segment.com
api.amplitude.com api2.amplitude.com api.eu.amplitude.com app.adjust.com
t.appsflyer.com events.appsflyer.com api2.branch.io
bam.nr-data.net js-agent.newrelic.com browser-intake-datadoghq.com browser-intake-datadoghq.eu
sb.scorecardresearch.com b.scorecardresearch.com pixel.quantserve.com secure.quantserve.com
dpm.demdex.net static.chartbeat.com ping.chartbeat.net
bidder.criteo.com static.criteo.net cdn.taboola.com trc.taboola.com widgets.outbrain.com
ib.adnxs.com secure.adnxs.com fastlane.rubiconproject.com ads.pubmatic.com hbopenbid.pubmatic.com
match.adsrvr.org x.bidswitch.net adx.adform.net
ms.applovin.com rt.applovin.com d.applovin.com config.unityads.unity3d.com auction.unityads.unity3d.com`)

// Dominios de Microsoft: se cortan con las protecciones de Windows, no con hosts.
var msSuffixes = strings.Fields(`microsoft.com windows.com windowsupdate.com live.com office.com office.net msn.com
bing.com microsoftonline.com azure.com visualstudio.com skype.com xboxlive.com windows.net msftconnecttest.com`)

func isMicrosoft(d string) bool {
	for _, s := range msSuffixes {
		if d == s || strings.HasSuffix(d, "."+s) {
			return true
		}
	}
	return false
}
