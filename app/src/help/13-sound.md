# Звук и видео

Простой способ - `SndPlaySound(файл, флаги)`; флаг 8 проигрывает по кругу,
пустое имя останавливает.

```
HANDLE snd
snd := AudioOpenSound("music.mid")
if (~snd != #0)
  AudioSetRepeat(~snd, 1)
  AudioPlay(~snd)
endif
```

Поддерживаются WAV, MIDI и MOD. Файл ищется рядом с проектом. Видео AVI:
`OpenVideo`, `CreateVideoFrame2d`, `VideoPlay2d`.

Браузер может не играть звук, пока вы не нажали что-нибудь на странице.
