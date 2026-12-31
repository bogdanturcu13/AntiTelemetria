package main

import (
	"image"
	"image/color"
	"image/png"
	"os"
	"path/filepath"
	"testing"
)

func TestStoreLogo(t *testing.T) {
	root := filepath.Join(t.TempDir(), "WindowsApps", "5319275A.WhatsApp_1.0_x64__cv1g1gvanyjgm")
	if err := os.MkdirAll(filepath.Join(root, "Assets"), 0755); err != nil {
		t.Fatal(err)
	}
	os.WriteFile(filepath.Join(root, "AppxManifest.xml"), []byte(`<Package><Applications>
<Application Id="Otra" Executable="Otra.exe"><uap:VisualElements Square44x44Logo="Assets\Otra.png"/></Application>
<Application Id="App" Executable="WhatsApp.exe" EntryPoint="x"><uap:VisualElements Square150x150Logo="Assets\Grande.png" Square44x44Logo="Assets\Logo.png"/></Application>
</Applications></Package>`), 0644)
	for n, s := range map[string]int{"Logo.scale-100.png": 44, "Logo.targetsize-32_altform-unplated.png": 32, "Logo.targetsize-256_altform-unplated.png": 256, "Logo.targetsize-32_contrast-black.png": 32, "Otra.scale-100.png": 44} {
		im := image.NewNRGBA(image.Rect(0, 0, s, s))
		c := color.NRGBA{200, 0, 0, 255}
		if n == "Logo.targetsize-32_altform-unplated.png" {
			c = color.NRGBA{0, 200, 0, 128}
		}
		for i := 0; i < s*s; i++ {
			im.Set(i%s, i/s, c)
		}
		f, _ := os.Create(filepath.Join(root, "Assets", n))
		png.Encode(f, im)
		f.Close()
	}
	i := storeLogo(filepath.Join(root, "WhatsApp.exe"))
	if i == nil || i.W != 32 || len(i.Pix) != 32*32*4 {
		t.Fatalf("logotipo equivocado: %+v", i)
	}
	if p := i.Pix[:4]; p[1] < 198 || p[1] > 202 || p[3] < 127 || p[3] > 129 {
		t.Fatal("color o transparencia mal:", p)
	}
	if storeLogo(filepath.Join(t.TempDir(), "normal.exe")) != nil {
		t.Fatal("no es de la Store")
	}
	if b := shrink(image.NewNRGBA(image.Rect(0, 0, 256, 256)), 64); b.W != 64 || b.H != 64 {
		t.Fatal("no se reduce")
	}
}

func TestMoved(t *testing.T) {
	d := t.TempDir()
	n := filepath.Join(d, "app-1.0.10", "Discord.exe")
	os.MkdirAll(filepath.Dir(n), 0755)
	os.WriteFile(n, nil, 0644)
	if p := moved(filepath.Join(d, "app-1.0.9", "Discord.exe")); p != n {
		t.Fatal(p)
	}
	if p := moved("Sistema"); p != "Sistema" {
		t.Fatal(p)
	}
}

func TestOwners(t *testing.T) {
	d := filepath.Join(t.TempDir(), "Microsoft VS Code")
	os.MkdirAll(filepath.Join(d, "bin"), 0755)
	for _, n := range []string{"Code.exe", "unins000.exe", filepath.Join("bin", "code-tunnel.exe")} {
		os.WriteFile(filepath.Join(d, n), nil, 0644)
	}
	if l := owners(filepath.Join(d, "bin", "code-tunnel.exe")); len(l) != 1 || l[0] != filepath.Join(d, "Code.exe") {
		t.Fatal(l)
	}
}
