## Cena en Barranco

Miré **tres sitios** con buena nota y a poca distancia. El precio sale de [p. 12](file:///Users/demo/guia-gastronomica.pdf#page=12&find=carta%20de%20verano) y el aforo de [Ventas!B7](file:///Users/demo/cifras.xlsx#sheet=Ventas&cell=B7). Más en [la web](https://example.com).

1. Canta Rana para ceviche
2. Isolina para criollo
   - pide reserva
- [x] comprobar horarios
- [ ] reservar mesa

> Los precios son del sitio de ejemplo.

```places
{"title":"Cevicherías en Barranco","places":[
 {"image":"https://fotos.example.com/plato.jpg","name":"Canta Rana","lat":-12.1488,"lon":-77.0215,"address":"Génova 101","category":"restaurant","rating":4.5,"reviews":2100,"price":"$$","hours":"Abierto hasta las 17:00","phone":"+51 1 2477274","url":"https://example.com","note":"Pide el ceviche mixto"},
 {"name":"Isolina","lat":-12.1437,"lon":-77.0221,"address":"Av. San Martín 101","category":"restaurant","rating":4.6,"reviews":5300,"price":"$$$","phone":"+51 1 2475075"},
 {"name":"Café Bisetti","lat":-12.1502,"lon":-77.0207,"address":"Pedro de Osma 116","category":"cafe","rating":4.4},
 {"name":"Sitio sin punto en el mapa","category":"bar","note":"Sale en la lista, no en el mapa"}]}
```

```cards
{"title":"Menús para comparar","cards":[
 {"image":"https://fotos.example.com/plato.jpg","title":"Degustación","subtitle":"Canta Rana","price":"S/ 95","before":"S/ 110","rating":4.7,"badge":"Mejor valorado","facts":[["Platos","5"],["Bebida","Incluida"]],"url":"https://example.com"},
 {"title":"Clásico","subtitle":"Isolina","price":"S/ 78","rating":4.6,"facts":[["Platos","3"],["Bebida","Aparte"]],"url":"https://example.com"},
 {"title":"Ligero","subtitle":"Bisetti","price":"S/ 42","rating":4.4,"facts":[["Platos","2"],["Bebida","Café"]]}]}
```

### Cifras

| Sitio | Reseñas | Nota | Precio medio |
|:--|--:|:-:|--:|
| Canta Rana | 2 100 | 4,5 | S/ 60 |
| Isolina | 5 300 | 4,6 | S/ 85 |
| Café Bisetti | 1 450 | 4,4 | S/ 35 |

```chart
{"kind":"bar","title":"Precio medio por persona","unit":"S/","labels":["Canta Rana","Isolina","Bisetti"],"series":[{"name":"Precio","values":[60,85,35]}]}
```

```chart
{"kind":"line","title":"Reservas de la semana","labels":["2026-12-14","2026-12-15","2026-12-16","2026-12-17","2026-12-18","2026-12-19","2026-12-20"],"series":[{"name":"Canta Rana","values":[12,14,11,18,25,31,22]},{"name":"Isolina","values":[20,19,24,22,33,41,37]}]}
```

```chart
{"kind":"donut","title":"Presupuesto","unit":"S/","labels":["Cena","Taxi","Postre"],"series":[{"name":"S/","values":[95,30,18]}]}
```

```chart
{"kind":"stat","title":"Total estimado","value":143,"unit":"S/","delta":-8.5,"caption":"Frente al sábado pasado","series":[{"name":"t","values":[180,170,165,150,143]}]}
```

```timeline
{"title":"Sábado en Barranco","steps":[
 {"time":"18:00","title":"Puente de los Suspiros","detail":"Paseo de media hora","lat":-12.1493,"lon":-77.0222,"done":true},
 {"time":"19:30","title":"Cena en Canta Rana","detail":"Reserva a tu nombre","lat":-12.1488,"lon":-77.0215},
 {"time":"21:30","title":"Café y vuelta"}]}
```

```ask
{"title":"Para afinar","fields":[
 {"id":"zona","label":"Zona","kind":"one","options":["Barranco","Miraflores","Surco"]},
 {"id":"gusto","label":"Te gusta","kind":"many","options":["Ceviche","Parrilla","Criollo","Nikkei"]},
 {"id":"tope","label":"Hasta","kind":"range","min":20,"max":200,"step":10,"unit":"S/","value":80},
 {"id":"nota","label":"Algo más","kind":"text"}],"send":"Buscar"}
```

```sh
curl -s https://example.com/menu.json | jq '.platos[] | select(.precio < 40) | .nombre' --raw-output
```

```places
{"places": []}
```
