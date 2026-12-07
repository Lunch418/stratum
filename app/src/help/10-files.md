# Файлы и потоки

Файлы читаются и пишутся через **потоки**. Модель может писать только в папку
проекта и во временную папку; отказ появляется в панели "Сообщения".

```
HANDLE f
STRING line
f := CreateStream("FILE", "data.txt", "CREATE")
WriteLn(~f, "первая строка")
CloseStream(~f)
f := CreateStream("FILE", "data.txt", "READONLY")
while (!Eof(~f))
  line := ReadLn(~f)
  LogMessage(~line)
endwhile
CloseStream(~f)
```

`CreateStream("MEMORY", "", "")` - поток в памяти. Числа пишутся и читаются
функциями `Write` и `Read`. Папки: `CreateDir`, `GetFileList`, `FileExist`,
`FileCopy`, `FileDelete`.

Таблицы DBF обслуживают функции `Db...`.
