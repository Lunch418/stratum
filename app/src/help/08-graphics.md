# 2D-графика

Рисование идёт в **графическом пространстве** окна. Сначала создают окно и
инструменты (перо, кисть, шрифт), потом объекты. Объекты остаются на листе:
каждый такт их не перерисовывают, а двигают и изменяют. Начало координат - левый
верхний угол, ось Y направлена вниз.

```
FLOAT ready, t
HANDLE hs, pen, brush, line
if (~ready == 0)
  hs := LoadSpaceWindow("График", "", "")
  pen := CreatePen2d(~hs, 0, 2, RGB(0, 80, 200), 13)
  brush := CreateBrush2d(~hs, 0, 0, RGB(255, 220, 0), 0, 13)
  line := CreatePolyLine2d(~hs, ~pen, ~brush, 20, 20, 60, 20, 60, 60, 20, 60, 20, 20)
  ready := 1
endif
t := t + 0.1
SetObjectOrg2d(~hs, ~line, 100 + 80 * sin(~t), 50)
```

## Текст
Эти строки добавьте в блок инициализации из примера выше (дескрипторы там читайте через `~`).
```
font := CreateFont2d(~hs, "Arial", 16, 0)
str := CreateString2d(~hs, "t = 0")
text := CreateText2d(~hs, ~font, ~str, RGB(0, 0, 0), RGB(255, 255, 255))
obj := CreateRasterText2d(~hs, ~text, 20, 100, 0)
SetString2d(~hs, ~str, "t = " + String(~t))
```

## Полезные функции
`SetObjectSize2d`, `RotateObject2d`, `HideObject2d`, `ShowObject2d`,
`DeleteObject2d`, `ObjectToTop2d`, `CreateGroup2d`, `GetObjectFromPoint2d`,
`IsObjectsIntersect2d`, `CreateBitmap2d`, `CreateControlObject2d`.

## 3D
Есть трёхмерные пространства (функции `...3d`) и функции Ogre 3D; сцена Ogre
рисуется программно, без видеокарты.
