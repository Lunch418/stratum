# Окна и диалоги

Окно обозначается **именем**; повторное открытие с тем же именем не создаёт
второго окна.

```
HANDLE hs
hs := LoadSpaceWindow("Пульт", "", "")
SetClientSize("Пульт", 400, 300)
SetWindowTitle("Пульт", "Пульт управления")
```

Другие функции: `CloseWindow`, `ShowWindow`, `IsWindowExist`, `SetWindowPos`,
`GetClientWidth`, `OpenSchemeWindow`, `CreateWindowEx`.

## Диалоги
`MessageBox`, `InputBox`, `FileLoadDialog`, `FileSaveDialog`,
`ChoseColorDialog`. В командной строке (`stratum run`) диалоги не показываются и
возвращают ответ по умолчанию.
