#!/usr/bin/env python3
"""Build app/src/lang-data.json from our own reference sources.

Inputs: docs/lang/signatures.json (names and argument types),
docs/lang/ref/*.txt (our descriptions: "## group", "Name: text", indented
example lines) and docs/lang/constants.json. Nothing is read from the
original help, so regeneration cannot bring its text back.
"""
import glob
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

OBJECTS = {
    "AnimationState": "Анимация", "Billboard": "Спрайт-билборд", "BillboardSet": "Набор билбордов",
    "Bone": "Кость скелета", "Camera": "Камера", "Collision": "Пересечения лучом",
    "Compositor": "Постобработка", "Entity": "Модель (Entity)", "Light": "Источник света",
    "ManualObject": "Объект, задаваемый вручную", "Material": "Материал", "Movable": "Объект сцены",
    "MovableText": "Текст в сцене", "Node": "Узел", "Overlay": "Наложение",
    "OverlayContainer": "Контейнер наложения", "OverlayElement": "Элемент наложения",
    "ParticleSystem": "Система частиц", "Pass": "Проход материала", "RenderTexture": "Текстура для рендера",
    "RenderWindow": "Окно рендера", "Root": "Движок", "Scene": "Сцена", "SceneNode": "Узел сцены",
    "StringInterface": "Параметры объекта по именам", "Technique": "Техника материала",
    "TextureUnitState": "Текстурный блок", "Viewport": "Область вывода",
}

# property name (after Get/Set) -> Russian noun phrase
PROPS = dict(p.split("=", 1) for p in """Alignment=выравнивание;AlphaRejectSettings=отсечение по альфа-каналу
Ambient=фоновый цвет;AmbientLight=фоновый свет сцены;AnimationState=анимацию;AspectRatio=отношение сторон
Attenuation=затухание света;AutoTracking=слежение за целью;BackgroundColour=цвет фона;BestTechnique=лучшую технику
Billboard=билборд;BillboardType=тип билбордов;Bone=кость;BoundingBox=габаритный параллелепипед;Camera=камеру
Caption=надпись;CastShadows=признак отбрасывания теней;CharacterHeight=высоту букв;Child=дочерний элемент
ChildCount=число дочерних элементов;Color=цвет;Colour=цвет;ColourWriteEnabled=запись цвета
CommonDirection=общее направление;CommonUpVector=общий вектор "вверх";Compositor=эффект постобработки
Count=количество;CullingMode=отсечение граней;CursorHovered=признак курсора над окном;CursorPosition=положение курсора
DefaultDimensions=размеры по умолчанию;DepthCheckEnabled=проверку глубины;DepthFunction=функцию сравнения глубины
DepthWriteEnabled=запись глубины;DerivedPosition=итоговую позицию в мире;DerivedRotationQuaternion=итоговый поворот в мире
DerivedScale=итоговый масштаб в мире;Diffuse=рассеянный цвет;DiffuseColour=рассеянный цвет света;Dimensions=размеры
Distance=расстояние;Dynamic=признак изменяемой геометрии;Enabled=признак включения;Entity=модель по имени
FOV=угол обзора;FarClipDistance=дальнюю плоскость отсечения;FocalLength=фокусное расстояние;Fog=туман
FontName=шрифт;FrustumOffset=смещение пирамиды видимости;GlobalTranslation=смещение в мировых осях
IndexCount=число индексов;KeyboardButtonPressed=нажатие клавиши;Length=длительность;Light=источник света по имени
LightingEnabled=освещение;LocalTranslation=смещение в своих осях;Loop=зацикливание
ManuallyControlled=ручное управление;Material=материал;MaterialName=имя материала;MetricsMode=единицы измерения
MouseButtonPressed=нажатие кнопки мыши;Name=имя;NearClipDistance=ближнюю плоскость отсечения
NumBillboards=число билбордов;NumChildren=число дочерних узлов;NumCompositors=число эффектов;NumObjects=число объектов
Object=объект;OverlaysEnabled=показ наложений;Parameter=значение параметра;ParameterCount=число параметров
ParameterDescription=описание параметра;ParameterName=имя параметра;ParameterType=тип параметра;Parent=родителя
ParticleSystem=систему частиц по имени;PassByIndex=проход по номеру;PassByName=проход по имени
PolygonMode=режим вывода граней;Position=позицию;PowerScale=множитель яркости;Primary=основное окно
ProjectionType=тип проекции;Ray=луч через точку экрана;ResultCount=число найденных пересечений
RootSceneNode=корневой узел;Rotate=поворот;Rotation=поворот;RotationAxis=поворот вокруг оси
RotationEulerXYZ=поворот углами Эйлера в порядке XYZ;RotationEulerXZY=поворот углами Эйлера в порядке XZY
RotationEulerYXZ=поворот углами Эйлера в порядке YXZ;RotationEulerYZX=поворот углами Эйлера в порядке YZX
RotationEulerZXY=поворот углами Эйлера в порядке ZXY;RotationEulerZYX=поворот углами Эйлера в порядке ZYX
RotationQuaternion=поворот кватернионом;Scale=масштаб;Scene=сцену;SceneBlending=режим смешивания
SceneNode=узел по имени;Scroll=сдвиг;SelfIllumination=цвет свечения;ShadingMode=способ закраски
ShadowTechnique=способ построения теней;Shininess=блеск;Size=размер;SkyBox=небесный куб;SpaceWidth=ширину пробела
Specular=цвет блика;SpecularColour=цвет блика света;SpotlightRange=конус прожектора
SubEntityCount=число частей модели;TechniqueByIndex=технику по номеру;TechniqueByName=технику по имени
TextAlignment=выравнивание текста;Texture=текстуру;TextureUnitStateByIndex=текстурный блок по номеру
TextureUnitStateByName=текстурный блок по имени;Time=время;TimePosition=текущее время анимации;Type=тип
VertexCount=число вершин;Viewport=область вывода;ViewportCount=число областей вывода;Visible=видимость
Weight=вес при смешивании;WheelPosition=положение колеса мыши;WorldGeometry=статическую геометрию;ZOrder=порядок наложения"""
             .replace("\n", ";").split(";"))

VERBS = dict(p.split("=", 1) for p in """Create=создать;CreateEx=создать с дополнительными параметрами
Create2=создать (расширенный вариант);Destroy=удалить;Get=получить по имени;AddChild=добавить дочерний элемент
RemoveChild=убрать дочерний элемент;AddCompositor=добавить эффект;RemoveCompositor=убрать эффект
AddResourceLocation=добавить папку или архив с ресурсами;AddResourceLocationFromConfigFile=взять папки ресурсов из файла настроек
AddTime=продвинуть анимацию на заданное время;AttachObject=прикрепить объект;DetachObject=открепить объект
Begin=начать описание геометрии;End=завершить описание геометрии;Clear=очистить;Colour=цвет текущей вершины
Position=добавить вершину;Normal=нормаль текущей вершины;TextureCoord=текстурные координаты вершины
Index=добавить индекс вершины;ConvertToMesh=преобразовать в сетку (mesh);CreateBillboard=добавить билборд
RemoveBillboard=удалить билборд;EstimateIndexCount=подсказать число индексов;EstimateVertexCount=подсказать число вершин
FindElementAt=найти элемент в точке;Initialise=инициализировать;InitialiseAllResourceGroups=подготовить все ресурсы
IsContainer=узнать, является ли контейнером;IsInitialised=узнать, инициализирован ли;Load=загрузить из файла dotScene
RayCast=найти объекты на луче;Sort=отсортировать результаты по расстоянию;RenderOneFrame=нарисовать один кадр
Reset=вернуть в исходное положение;RestoreConfig=восстановить настройки;SaveConfig=сохранить настройки
ShowConfigDialog=показать диалог настроек;ToggleFullscreen=переключить полный экран""".replace("\n", ";").split(";"))


def ogre(name):
    cls, _, method = name.partition("_")
    obj = OBJECTS[cls]
    if method in VERBS:
        return f"{obj}: {VERBS[method]}."
    verb = "получить" if method.startswith("Get") else "задать"
    return f"{obj}: {verb} {PROPS[method[3:]]}."


def main():
    ref, group, last = {}, None, None
    for path in sorted(glob.glob(str(ROOT / "docs/lang/ref/*.txt"))):
        for line in open(path, encoding="utf-8").read().splitlines():
            if line.startswith("## "):
                group = line[3:]
            elif line.startswith("    "):
                ref[last]["example"] = (ref[last].get("example", "") + "\n" + line[4:]).strip("\n")
            elif line.strip():
                name, desc = line.split(": ", 1)
                last = name.lower()
                assert last not in ref, "duplicate " + name
                ref[last] = {"desc": desc, "group": group}

    functions, used, missing = [], set(), []
    for name, sig in json.load(open(ROOT / "docs/lang/signatures.json", encoding="utf-8")):
        entry = ref.get(name.lower())
        used.add(name.lower())
        if entry is None:
            if name.partition("_")[0] not in OBJECTS:
                missing.append(name)
                continue
            entry = {"desc": ogre(name), "group": "Ogre 3D"}
        functions.append({"name": name, "sig": sig, **entry})
    extra = set(ref) - used
    assert not missing and not extra, f"no description: {missing}; unknown: {sorted(extra)}"

    constants = [{"name": c["name"], "value": c["value"]}
                 for c in json.load(open(ROOT / "docs/lang/constants.json", encoding="utf-8"))]
    out = ROOT / "app/src/lang-data.json"
    out.write_text(json.dumps({"functions": functions, "constants": constants}, ensure_ascii=False), encoding="utf-8")
    print(f"functions: {len(functions)}, constants: {len(constants)}")


if __name__ == "__main__":
    main()
