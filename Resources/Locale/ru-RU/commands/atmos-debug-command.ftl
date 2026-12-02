cmd-atvrange-desc = Задаёт диапазон отладки атмосферы (два числа с плавающей точкой: начало [red] и конец [blue])
cmd-atvrange-help = Использование: {$command} <начало> <конец>
cmd-atvrange-error-start = Некорректное число START
cmd-atvrange-error-end = Некорректное число END
cmd-atvrange-error-zero = Масштаб не может быть нулевым, иначе в AtmosDebugOverlay произойдёт деление на ноль.

cmd-atvmode-desc = Задаёт режим отладки атмосферы. При этом масштаб автоматически сбрасывается.
cmd-atvmode-help = Использование: {$command} <TotalMoles/GasMoles/Temperature> [<ID газа (для GasMoles)>]
cmd-atvmode-error-invalid = Недопустимый режим
cmd-atvmode-error-target-gas = Для этого режима необходимо указать целевой газ.
cmd-atvmode-error-out-of-range = ID газа не распознан или вне допустимого диапазона.
cmd-atvmode-error-info = Для этого режима дополнительная информация не требуется.

cmd-atvcbm-desc = Переключает с красно-зелёно-синего на оттенки серого
cmd-atvcbm-help = Использование: {$command} <true/false>
cmd-atvcbm-error = Недопустимый флаг
