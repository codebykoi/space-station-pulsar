command-help-usage = Использование:
command-help-invertible = Поведение этой команды можно инвертировать с помощью префикса «not».
command-description-tpto = Телепортирует указанные сущности к целевой сущности.
command-description-player-list = Возвращает список всех игровых сессий.
command-description-player-self = Возвращает текущую игровую сессию.
command-description-player-imm = Возвращает сессию, связанную с игроком, указанным в аргументе.
command-description-player-entity = Возвращает сущности указанных сессий.
command-description-self = Возвращает текущую привязанную сущность.
command-description-physics-velocity = Возвращает скорость указанных сущностей.
command-description-physics-angular-velocity = Возвращает угловую скорость указанных сущностей.
command-description-buildinfo = Выводит сведения о сборке игры.
command-description-cmd-list = Возвращает список всех команд для данной стороны.
command-description-explain = Объясняет указанное выражение, выводя описания и сигнатуры команд. Работает только с корректными выражениями — команды, которые не удалось разобрать, объяснить нельзя.
command-description-search = Ищет указанное значение во входных данных.
command-description-stopwatch = Измеряет время выполнения заданного выражения.
command-description-types-consumers = Выводит все команды, способные принимать заданный тип.
command-description-types-tree = Отладочный инструмент: возвращает все типы, к которым интерпретатор команд может привести входные данные.
command-description-types-gettype = Возвращает тип входных данных.
command-description-types-fullname = Возвращает полное имя типа входных данных согласно CoreCLR.
command-description-as =
    Приводит входные данные к заданному типу.
    По сути — подсказка типа, если вы знаете тип, а интерпретатор — нет.
command-description-count = Считает количество элементов во входных данных и возвращает целое число.
command-description-map = Применяет заданный блок к каждому элементу входных данных.
command-description-select =
    Выбирает N объектов или N% объектов из входных данных.
    Команду можно инвертировать с помощью not, чтобы она выбирала всё, кроме N объектов.
command-description-comp = Возвращает заданный компонент из входных сущностей, отбрасывая сущности без этого компонента.
command-description-delete = Удаляет входные сущности.
command-description-ent = Возвращает указанный ID сущности.
command-description-entities = Возвращает все сущности на сервере.
command-description-paused = Фильтрует входные сущности по признаку приостановки.
command-description-with = Фильтрует входные сущности по наличию заданного компонента.
command-description-fuck = Выбрасывает исключение.
command-description-ecscomp-listty = Перечисляет все зарегистрированные типы компонентов.
command-description-cd = Изменяет текущий каталог сессии на указанный относительный или абсолютный путь.
command-description-ls-here = Выводит содержимое текущего каталога.
command-description-ls-in = Выводит содержимое указанного относительного или абсолютного пути.
command-description-methods-get = Возвращает все методы, связанные с входным типом.
command-description-methods-overrides = Возвращает все методы, переопределённые во входном типе.
command-description-methods-overridesfrom = Возвращает все методы, переопределённые входным типом из указанного типа.
command-description-cmd-moo = Задаёт важные вопросы.
command-description-cmd-descloc = Возвращает строку локализации для описания команды.
command-description-cmd-getshim = Возвращает шим выполнения команды.
command-description-help = Даёт краткую справку по использованию toolshed.
command-description-ioc-registered = Возвращает все типы, зарегистрированные в IoCManager в текущем потоке (обычно в игровом потоке).
command-description-ioc-get = Получает экземпляр регистрации IoC.
command-description-loc-tryloc = Пытается получить строку локализации и возвращает null, если это не удалось.
command-description-loc-loc = Возвращает строку локализации, а при неудаче — нелокализованную строку.
command-description-physics-angular_velocity = Возвращает угловую скорость указанных сущностей.
command-description-vars = Выводит список всех переменных, заданных в этом сеансе.
command-description-any = Возвращает true, если во входных данных есть значения, иначе false.
command-description-contains = Возвращает, содержит ли входная перечислимая коллекция указанное значение.
command-description-ArrowCommand = Присваивает входные данные переменной.
command-description-isempty = Возвращает true, если входные данные пусты, иначе false.
command-description-isnull = Возвращает true, если входные данные равны null, иначе false.
command-description-unique = Фильтрует входную последовательность на уникальность, удаляя повторяющиеся значения.
command-description-where = Принимает входную последовательность IEnumerable<T> и блок с сигнатурой T → bool, который решает, должно ли каждое входное значение попасть в выходную последовательность.
command-description-do = Обратная совместимость с BQL: применяет заданные старые команды к входной последовательности.
command-description-named = Фильтрует входные сущности по имени с помощью регулярного выражения ^selector$.
command-description-prototyped = Фильтрует входные сущности по их прототипу.
command-description-nearby = Создаёт новый список всех сущностей рядом с входными в заданном радиусе.
command-description-first = Возвращает первую запись указанной перечислимой коллекции.
command-description-splat = «Разворачивает» блок, значение или переменную, создавая N копий в списке.
command-description-val = Приводит заданное значение, блок или переменную к указанному типу. В основном это обходной путь для текущих ограничений переменных.
command-description-var = Возвращает содержимое заданной переменной. Пытается автоматически определить тип переменной. Составным командам, изменяющим переменную, возможно, потребуется использовать команду «val».
command-description-actor-controlled = Фильтрует сущности по признаку активного управления.
command-description-actor-session = Возвращает сессии, связанные с входными сущностями.
command-description-physics-parent = Возвращает родителя (родителей) входных сущностей.
command-description-emplace =
    Выполняет заданный блок для его входных данных, помещая входное значение в переменную $value внутри блока.
    Дополнительно извлекает $wx, $wy, $proto, $desc, $name и $paused для сущностей.
    Также может иметь извлекаемые значения для других типов; обратитесь к документации по этому типу для получения дополнительной информации.
command-description-AddCommand = Выполняет числовое сложение.
command-description-SubtractCommand = Выполняет числовое вычитание.
command-description-MultiplyCommand = Выполняет числовое умножение.
command-description-DivideCommand = Выполняет числовое деление.
command-description-min = Возвращает минимум из двух значений.
command-description-max = Возвращает максимум из двух значений.
command-description-BitAndCommand = Выполняет побитовое И.
command-description-bitor = Выполняет побитовое ИЛИ.
command-description-BitXorCommand = Выполняет побитовое исключающее ИЛИ (XOR).
command-description-neg = Выполняет логическое отрицание входного значения.
command-description-GreaterThanCommand = Выполняет сравнение «больше», x > y.
command-description-LessThanCommand = Выполняет сравнение «меньше», x < y.
command-description-GreaterThanOrEqualCommand = Выполняет сравнение «больше или равно», x >= y.
command-description-LessThanOrEqualCommand = Выполняет сравнение «меньше или равно», x <= y.
command-description-EqualCommand = Выполняет сравнение на равенство и возвращает true, если входные значения равны.
command-description-NotEqualCommand = Выполняет сравнение на равенство и возвращает true, если входные значения не равны.
command-description-append = Добавляет значение в конец входной перечислимой коллекции.
command-description-DefaultIfNullCommand = Заменяет входное значение значением по умолчанию для его типа, если оно равно null, но только для типов-значений (не объектов).
command-description-OrValueCommand = Если входное значение равно null, использует указанное альтернативное значение.
command-description-DebugPrintCommand = Прозрачно выводит заданное значение — для отладочной печати при выполнении команды.
command-description-i = Целочисленная константа.
command-description-f = Константа с плавающей запятой.
command-description-s = Строковая константа.
command-description-b = Логическая константа.
command-description-join = Объединяет две последовательности в одну.
command-description-reduce =
    Принимает блок в качестве редьюсера и сворачивает последовательность в одно значение.
    Левая часть блока подразумевается, а правая сохраняется в $value.
command-description-rep = Повторяет входное значение N раз, образуя последовательность.
command-description-take = Берёт N значений из входной последовательности.
command-description-spawn-at = Создаёт сущность по указанным координатам.
command-description-spawn-on = Создаёт сущность на указанной сущности, по её координатам.
command-description-spawn-in = Создаёт сущность в указанном контейнере указанной сущности; если она туда не помещается, выбрасывает её по координатам этой сущности.
command-description-spawn-attached = Создаёт сущность, прикреплённую к указанной сущности, в точке (0 0) относительно неё.
command-description-mappos = Возвращает координаты сущности относительно её текущей карты.
command-description-pos = Возвращает координаты сущности.
command-description-tp-coords = Телепортирует указанные сущности к целевым координатам.
command-description-tp-to = Телепортирует указанные сущности к целевой сущности.
command-description-tp-into = Телепортирует указанные сущности «внутрь» целевой сущности, прикрепляя их в точке (0 0) относительно неё.
command-description-comp-get = Получает указанный компонент у указанной сущности.
command-description-comp-add = Добавляет указанный компонент указанной сущности.
command-description-comp-ensure = Обеспечивает наличие указанного компонента у указанной сущности.
command-description-comp-has = Проверяет, есть ли у указанной сущности указанный компонент.
command-description-AddVecCommand = Прибавляет скаляр (одно значение) к каждому элементу входных данных.
command-description-SubVecCommand = Вычитает скаляр (одно значение) из каждого элемента входных данных.
command-description-MulVecCommand = Умножает каждый элемент входных данных на скаляр (одно значение).
command-description-DivVecCommand = Делит каждый элемент входных данных на скаляр (одно значение).
command-description-rng-to = Возвращает число в диапазоне от входного значения (включительно) до аргумента (не включая его).
command-description-rng-from = Возвращает число в диапазоне от аргумента (включительно) до входного значения (не включая его).
command-description-rng-prob = Возвращает логическое значение на основе входной вероятности/шанса (от 0 до 1).
command-description-sum = Вычисляет сумму входных данных.
command-description-bin = «Раскладывает» входные данные по корзинам, подсчитывая, сколько раз встречается каждый уникальный элемент.
command-description-extremes = Возвращает значения с двух крайних концов списка, чередуя их.
command-description-sortby = Сортирует входные данные от меньшего к большему по вычисленному ключу.
command-description-sortmapby = Сортирует входные данные от меньшего к большему по вычисленному ключу, после чего заменяет значение на вычисленный ключ.
command-description-sort = Сортирует входные данные от меньшего к большему.
command-description-sortdownby = Сортирует входные данные от большего к меньшему по вычисленному ключу.
command-description-sortmapdownby = Сортирует входные данные от большего к меньшему по вычисленному ключу, после чего заменяет значение на этот вычисленный ключ.
command-description-sortdown = Сортирует входные данные от большего к меньшему.
command-description-iota = Возвращает список чисел от 1 до N.
command-description-to = Возвращает список чисел от N до M.
command-description-curtick = Текущий игровой тик.
command-description-curtime = Текущее игровое время (TimeSpan).
command-description-realtime = Текущее реальное время с момента запуска (TimeSpan).
command-description-servertime = Текущее серверное игровое время или ноль, если мы и есть сервер (TimeSpan).
command-description-replace = Заменяет входные сущности указанным прототипом, сохраняя позицию и поворот (и ничего больше).
command-description-allcomps = Возвращает все компоненты указанной сущности.
command-description-entitysystemupdateorder-tick = Выводит порядок обновления по тикам для систем сущностей.
command-description-entitysystemupdateorder-frame = Выводит порядок обновления по кадрам для систем сущностей.
command-description-more = Выводит содержимое $more, то есть всё, что Toolshed не вывел при выполнении последней команды.
command-description-ModulusCommand =
    Вычисляет остаток от деления двух значений.
    Обычно это остаток; см. документацию C# для соответствующего типа.
command-description-ModVecCommand = Выполняет операцию взятия остатка от деления входного значения на заданную константу справа.
command-description-BitAndNotCommand = Выполняет побитовое И-НЕ над входным значением.
command-description-bitornot = Выполняет побитовое ИЛИ-НЕ над входным значением.
command-description-BitXnorCommand = Выполняет побитовое исключающее ИЛИ-НЕ (XNOR) над входным значением.
command-description-BitNotCommand = Выполняет побитовое НЕ над входным значением.
command-description-abs = Вычисляет абсолютное значение входного числа (отбрасывает знак).
command-description-average = Вычисляет среднее (арифметическое среднее) входных значений.
command-description-bibytecount =
    Возвращает размер входного значения в байтах при условии, что оно реализует IBinaryInteger.
    Это НЕ sizeof.
command-description-shortestbitlength = Возвращает минимальное число бит, необходимое для представления входного значения.
command-description-countleadzeros = Считает количество ведущих двоичных нулей во входном значении.
command-description-counttrailingzeros = Считает количество замыкающих двоичных нулей во входном значении.
command-description-fpi = Число пи (3.14159...) в виде float.
command-description-fe = Число e (2.71828...) в виде float.
command-description-ftau = Число тау (6.28318...) в виде float.
command-description-fepsilon = Значение эпсилон для float, ровно 1.4e-45.
command-description-dpi = Число пи (3.14159...) типа double.
command-description-de = Число e (2.71828...) типа double.
command-description-dtau = Число тау (6.28318...) типа double.
command-description-depsilon = Значение эпсилон для double, ровно 4.9406564584124654E-324.
command-description-hpi = Число пи (3.14...) типа half.
command-description-he = Число e (2.71...) типа half.
command-description-htau = Число тау (6.28...) типа half.
command-description-hepsilon = Значение эпсилон для half, ровно 5.9604645E-08.
command-description-floor = Возвращает нижнюю границу входного значения (округление к нулю).
command-description-ceil = Возвращает верхнюю границу входного значения (округление от нуля).
command-description-round = Округляет входное значение.
command-description-trunc = Усекает входное значение.
command-description-round2frac = Округляет входное значение до указанного количества дробных знаков.
command-description-exponentbytecount = Возвращает количество байт, необходимое для хранения экспоненты.
command-description-significandbytecount = Возвращает количество байт, необходимое для хранения мантиссы.
command-description-significandbitcount = Возвращает точную длину мантиссы в битах.
command-description-exponentshortestbitcount = Возвращает минимальное количество бит, необходимое для хранения экспоненты.
command-description-stepnext = Переходит к следующему значению с плавающей запятой, прибавляя единицу к мантиссе с переносом.
command-description-stepprev = Переходит к предыдущему значению с плавающей запятой, вычитая единицу из мантиссы с заимствованием.
command-description-checkedto = Преобразует входной числовой тип в целевой, возвращая ошибку, если это невозможно.
command-description-saturateto =
    Преобразует входной числовой тип в целевой с насыщением, если значение выходит за пределы диапазона.
    Например, при преобразовании 382 в байт значение насыщается до 255 (максимального значения байта).
command-description-truncto =
    Преобразует входной числовой тип в целевой с усечением.
    Для целых чисел это побитовое приведение с расширением знака.
command-description-iscanonical = Возвращает, имеет ли входное значение каноническую форму.
command-description-iscomplex = Возвращает, является ли входное значение комплексным числом (по значению, а не по типу).
command-description-iseven =
    Возвращает, является ли входное значение чётным.
    Не javascript-пакет.
command-description-isodd = Возвращает, является ли входное значение нечётным.
command-description-isfinite = Возвращает, является ли входное значение конечным.
command-description-isimaginary = Возвращает, является ли входное значение чисто мнимым (без действительной части).
command-description-isinfinite = Возвращает, является ли входное значение бесконечным.
command-description-isinteger = Возвращает, является ли входное значение целым числом (по значению, а не по типу).
command-description-isnan =
    Возвращает, является ли входное значение «не числом» (NaN).
    Это особое значение с плавающей запятой, поэтому проверка идёт по значению, а не по типу.
command-description-isnegative = Возвращает, является ли входное значение отрицательным.
command-description-ispositive = Возвращает, является ли входное значение положительным.
command-description-isreal = Возвращает, является ли входное значение чисто вещественным (без мнимой части).
command-description-issubnormal = Возвращает, является ли входное значение субнормальным (денормализованным).
command-description-iszero = Возвращает, является ли входное значение нулём.
command-description-pow = Вычисляет степень: левый операнд возводится в степень правого. x^y.
command-description-sqrt = Вычисляет квадратный корень входного значения.
command-description-cbrt = Вычисляет кубический корень входного значения.
command-description-root = Вычисляет корень N-й степени входного значения.
command-description-hypot = Вычисляет гипотенузу треугольника по заданным катетам A и B.
command-description-sin = Вычисляет синус входного значения.
command-description-sinpi = Вычисляет синус входного значения, умноженного на пи.
command-description-asin = Вычисляет арксинус входного значения.
command-description-asinpi = Вычисляет арксинус входного значения, умноженного на пи.
command-description-cos = Вычисляет косинус входного значения.
command-description-cospi = Вычисляет косинус входного значения, умноженного на пи.
command-description-acos = Вычисляет арккосинус входного значения.
command-description-acospi = Вычисляет арккосинус входного значения, умноженного на пи.
command-description-tan = Вычисляет тангенс входного значения.
command-description-tanpi = Вычисляет тангенс входного значения, умноженного на пи.
command-description-atan = Вычисляет арктангенс входного значения.
command-description-atanpi = Вычисляет арктангенс входного значения, умноженного на пи.
command-description-iterate =
    Итерирует заданную функцию по входному значению N раз, возвращая список результатов.
    Это можно представить как последовательное применение функции к значению с сохранением всех промежуточных значений.
command-description-pick = Выбирает случайное значение из входных данных.
command-description-tee =
    Передаёт входное значение в указанный блок, игнорируя результат блока.
    По сути, это позволяет создать ветвление в коде для выполнения нескольких операций над одним значением.
command-description-cmd-info =
    Возвращает CommandSpec для указанной команды.
    Само по себе это означает вывод справочного сообщения команды.
command-description-comp-rm = Удаляет заданный компонент у сущности.

command-description-overlay-toggle = Включает или отключает оверлей.
command-description-overlay-add = Добавить оверлей (если он ещё не существует)
command-description-overlay-remove = Удалить оверлей
