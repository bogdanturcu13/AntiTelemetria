package main

import (
	"image"
	_ "image/png"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
)

// Logotipo de cada aplicación: el de su ejecutable o, si viene de la Microsoft Store, el de su
// paquete. Los servicios y los programas sin logotipo llevan el icono que les pone Windows.
func appIcon(id string) *rgba {
	path, svc, _ := strings.Cut(id, "|")
	if home, err := os.UserHomeDir(); err == nil && strings.HasPrefix(path, `C:\Users\demo\`) {
		path = home + strings.TrimPrefix(path, `C:\Users\demo`) // en la demostración, el de este PC si está instalado
	}
	path = moved(path)
	if i := storeLogo(path); i != nil {
		return i
	}
	if i := iconRGBA(path); i != nil {
		return i
	}
	if svc == "" {
		for _, p := range owners(path) {
			if i := iconRGBA(p); i != nil {
				return i
			}
		}
	}
	return systemIcon(path, svc)
}

// owners busca el programa al que pertenece un auxiliar sin logotipo (Stremio-4\QtWebEngineProcess.exe
// es de stremio.exe): el que se llama como una de las carpetas en las que está.
func owners(path string) (l []string) {
	dir := filepath.Dir(path)
	for i := 0; i < 5 && filepath.IsAbs(dir) && dir != filepath.Dir(dir); i++ {
		folder := strings.ToLower(filepath.Base(dir))
		if folder == "windows" || folder == "system32" || strings.HasPrefix(folder, "program") {
			break
		}
		exes, _ := filepath.Glob(filepath.Join(dir, "*.exe"))
		for _, p := range exes {
			n := strings.ToLower(strings.TrimSuffix(filepath.Base(p), filepath.Ext(p)))
			if p != path && len(n) > 3 && strings.Contains(folder, n) {
				l = append(l, p)
			}
		}
		dir = filepath.Dir(dir)
	}
	return
}

// moved busca un programa que al actualizarse ha cambiado de carpeta (Discord\app-1.0.9\Discord.exe).
func moved(path string) string {
	if !filepath.IsAbs(path) {
		return path
	}
	if _, err := os.Stat(path); err == nil {
		return path
	}
	dir := filepath.Dir(path)
	best, when := path, int64(0)
	l, _ := filepath.Glob(filepath.Join(filepath.Dir(dir), "*", filepath.Base(path)))
	for _, p := range l {
		if s, err := os.Stat(p); err == nil && s.ModTime().Unix() >= when {
			best, when = p, s.ModTime().Unix()
		}
	}
	return best
}

var (
	appRe  = regexp.MustCompile(`(?s)<Application\s([^>]*)>(.*?)</Application>`)
	exeRe  = regexp.MustCompile(`Executable="([^"]+)"`)
	logoRe = regexp.MustCompile(`Square44x44Logo="([^"]+)"`)
	sizeRe = regexp.MustCompile(`(targetsize|scale)-(\d+)`)
)

// storeLogo lee el logotipo de una aplicación de la Microsoft Store: su ejecutable no suele llevarlo.
func storeLogo(path string) *rgba {
	i := strings.Index(strings.ToLower(path), `windowsapps`+string(filepath.Separator))
	if i < 0 {
		return nil
	}
	rest := path[i+len("windowsapps")+1:]
	pkg, exe, ok := strings.Cut(rest, string(filepath.Separator))
	if !ok {
		return nil
	}
	root := path[:len(path)-len(rest)] + pkg
	b, err := os.ReadFile(filepath.Join(root, "AppxManifest.xml"))
	if err != nil {
		return nil
	}
	logo := ""
	for _, m := range appRe.FindAllStringSubmatch(string(b), -1) {
		l := logoRe.FindStringSubmatch(m[2])
		if l == nil {
			continue
		}
		e := exeRe.FindStringSubmatch(m[1])
		same := e != nil && strings.EqualFold(filepath.Base(strings.ReplaceAll(e[1], `\`, "/")), filepath.Base(exe))
		if logo == "" || same {
			logo = l[1]
		}
		if same {
			break
		}
	}
	if logo == "" {
		return nil
	}
	file := filepath.Join(root, filepath.FromSlash(strings.ReplaceAll(logo, `\`, "/")))
	ext := filepath.Ext(file)
	l, _ := filepath.Glob(strings.TrimSuffix(file, ext) + ".*" + ext)
	best, score := file, -1
	for _, p := range l {
		n := strings.ToLower(filepath.Base(p))
		if strings.Contains(n, "contrast") || strings.Contains(n, "lightunplated") {
			continue
		}
		m := sizeRe.FindStringSubmatch(n)
		if m == nil {
			continue
		}
		px, _ := strconv.Atoi(m[2])
		if m[1] == "scale" {
			px = px * 44 / 100
		}
		s := 1000 - px // el más pequeño que llegue a 32 puntos
		if px < 32 {
			s = px
		}
		if strings.Contains(n, "unplated") {
			s += 2000 // sin la placa de color de los mosaicos
		}
		if s > score {
			best, score = p, s
		}
	}
	f, err := os.Open(best)
	if err != nil {
		return nil
	}
	defer f.Close()
	im, _, err := image.Decode(f)
	if err != nil {
		return nil
	}
	return shrink(im, 64)
}

// shrink pasa la imagen a RGBA y la reduce, promediando, hasta que quepa en max.
func shrink(im image.Image, max int) *rgba {
	r := im.Bounds()
	k := 1
	for r.Dx()/k > max || r.Dy()/k > max {
		k++
	}
	w, h := r.Dx()/k, r.Dy()/k
	if w == 0 || h == 0 {
		return nil
	}
	o := &rgba{W: w, H: h, Pix: make([]byte, 0, w*h*4)}
	for y := 0; y < h; y++ {
		for x := 0; x < w; x++ {
			var c [4]uint32
			for j := 0; j < k*k; j++ {
				p, q, s, a := im.At(r.Min.X+x*k+j%k, r.Min.Y+y*k+j/k).RGBA()
				c[0], c[1], c[2], c[3] = c[0]+p>>8, c[1]+q>>8, c[2]+s>>8, c[3]+a>>8
			}
			for n := 0; n < 3; n++ { // RGBA() viene multiplicado por la transparencia
				v := uint32(0)
				if c[3] > 0 {
					v = min(255, c[n]*255/c[3])
				}
				o.Pix = append(o.Pix, byte(v))
			}
			o.Pix = append(o.Pix, byte(c[3]/uint32(k*k)))
		}
	}
	return o
}
