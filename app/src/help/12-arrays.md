# Динамические массивы

Массив создаётся функцией `new`, элементы добавляются `vInsert` с указанием
типа. Номера элементов с нуля. Для простых типов имя поля - пустая строка; свой
тип может иметь именованные поля.

```
HANDLE a
a := new()
vInsert(~a, "FLOAT")
vSet(~a, 0, "", 5)
vInsert(~a, "POINT")
vSet(~a, 1, "x", 10)
LogMessage(String(vGetCount(~a)) + " " + String(vGetF(~a, 1, "x")))
delete(~a)
```

`vSort`, `vDelete`, `vSave` и `vLoad` (через поток) - остальные операции.
