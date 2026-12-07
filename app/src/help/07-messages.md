# Сообщения: мышь и клавиатура

Имидж подписывается на события окна функцией `RegisterObject`. Когда событие
происходит, его текст выполняется вне очереди, а в объявленные переменные
записываются данные.

- `msg` - код события (константы `WM_...`);
- `xPos`, `yPos` - координаты мыши, `fwKeys` - кнопки (1 левая, 2 правая);
- `wVkey` - код клавиши для WM_KEYDOWN и WM_KEYUP;
- `wNotifyCode`, `lParam` - уведомление от элемента управления и его дескриптор.

```
FLOAT msg, xPos, yPos, ready
HANDLE hs
if (~ready == 0)
  hs := LoadSpaceWindow("Клик", "", "")
  RegisterObject(~hs, 0, "", WM_LBUTTONDOWN, 0)
  ready := 1
endif
if (msg == WM_LBUTTONDOWN)
  LogMessage("щелчок " + String(xPos) + ", " + String(yPos))
  msg := 0
endif
```

## SendMessage
`SendMessage(путь, класс, "моя", "его")` копирует переменную в получателя,
выполняет его текст и копирует значение обратно. Если путь пуст, сообщение
получают все имиджи указанного класса.
