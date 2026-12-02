handcuff-component-target-self = Вы начинаете связывать себя.
handcuff-component-cuffs-broken-error = Наручники сломаны!
handcuff-component-target-has-no-hands-error = {$targetName} без рук!
handcuff-component-target-has-no-free-hands-error = {$targetName} без свободных рук!
handcuff-component-too-far-away-error = Вы слишком далеко, чтобы использовать наручники!
handcuff-component-start-cuffing-observer = {$user} начинает связывать {$target}!
handcuff-component-start-cuffing-self-observer = {$user} начинает связывать {REFLEXIVE($target)}.
handcuff-component-start-cuffing-target-message = Вы начинаете связывать {$targetName}.
handcuff-component-start-cuffing-by-other-message = {$otherName} начинает связывать вас!
handcuff-component-cuff-observer-success-message = {$user} сковывает {$target}.
handcuff-component-cuff-self-observer-success-message = {$user} сковывает { GENDER($target) ->
        [male] самого себя
        [female] саму себя
       *[other] себя
    }.
handcuff-component-cuff-other-success-message = Вы успешно сковываете {$otherName}.
handcuff-component-cuff-by-other-success-message = {$otherName} сковывает вас!
handcuff-component-cuff-self-success-message = Вы сковываете себя.
handcuff-component-cuff-interrupt-message = Вас прервали, пока вы сковывали {$targetName}!
handcuff-component-cuff-interrupt-other-message = Вы прерываете {$otherName}, пока { GENDER($otherEnt) ->
        [male] он сковывает
        [female] она сковывает
        [epicene] они сковывают
       *[other] оно сковывает
    } вас!
handcuff-component-cuff-interrupt-self-message = Вас прервали, пока вы сковывали себя.
handcuff-component-cuff-interrupt-buckled-message = Вы не можете пристегнуться, пока скованы!
handcuff-component-cuff-interrupt-unbuckled-message = Вы не можете отстегнуться, пока скованы!
handcuff-component-cannot-drop-cuffs = Вам не удаётся надеть наручники на {$target}.
