cmd-substepatmos-desc = Выполняет один подшаг симуляции атмосферы (один атмосферный тик) для указанной сущности сетки. Неявно приостанавливает симуляцию атмосферы.
cmd-substepatmos-help = Использование: {$command} <EntityUid>

cmd-error-no-grid-provided-or-invalid-grid = Чтобы выполнить подшаг, нужно указать сущность сетки или стоять на сетке.
cmd-error-couldnt-parse-entity = Не удалось разобрать указанную сущность, либо она не существует. Попробуйте встать на сетку, для которой нужно выполнить подшаг.
cmd-error-no-gridatmosphere = У указанной сущности отсутствует GridAtmosphereComponent.
cmd-error-no-gastileoverlay = У указанной сущности отсутствует GasTileOverlayComponent.
cmd-error-no-mapgrid = У указанной сущности отсутствует MapGridComponent.
cmd-error-no-xform = У указанной сущности нет TransformComponent?
cmd-error-no-valid-map = Указанная сетка находится не на допустимой карте?

cmd-substepatmos-info-implicitly-paused-simulation = Симуляция атмосферы на {$grid} неявно приостановлена.
cmd-substepatmos-info-substepped-grid = Выполнен один подшаг (один атмосферный тик) симуляции атмосферы на {$grid}.

cmd-substepatmos-completion-grid-substep = EntityUid сетки, для которой нужно выполнить подшаг. Если оставить пустым, автоматически используется сетка, на которой вы стоите.
