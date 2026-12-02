### Interaction Messages

# System

## When trying to ingest without the required utensil... but you gotta hold it
ingestion-you-need-to-hold-utensil = Чтобы это съесть, вам понадобится {$utensil} в руке!

ingestion-try-use-is-empty = { GENDER($entity) ->
        [male] {CAPITALIZE(THE($entity))} пуст!
        [female] {CAPITALIZE(THE($entity))} пуста!
        [epicene] {CAPITALIZE(THE($entity))} пусты!
       *[other] {CAPITALIZE(THE($entity))} пусто!
    }
ingestion-try-use-wrong-utensil = {THE($food)}: {$utensil} не подходит, чтобы {$verb}.

ingestion-remove-mask = Сначала нужно снять {$entity}.

## Failed Ingestion

ingestion-you-cannot-ingest-any-more = Вы больше не можете {$verb}!
ingestion-other-cannot-ingest-any-more = { GENDER($target) ->
        [male] {CAPITALIZE(SUBJECT($target))} больше не может {$verb}!
        [female] {CAPITALIZE(SUBJECT($target))} больше не может {$verb}!
        [epicene] {CAPITALIZE(SUBJECT($target))} больше не могут {$verb}!
       *[other] {CAPITALIZE(SUBJECT($target))} больше не может {$verb}!
    }

ingestion-cant-digest = {THE($entity)} не переваривается!
ingestion-cant-digest-other = {CAPITALIZE(SUBJECT($target))} не может переварить {THE($entity)}.

## Action Verbs, not to be confused with Verbs

ingestion-verb-food = Есть
ingestion-verb-drink = Пить

# Edible Component

-edible-satiated = { $satiated ->
        [true] {" "}Больше { $verb } не хочется.
      *[false] {""}
    }

edible-nom = Ням. {$flavors}{ -edible-satiated(satiated: $satiated, verb: "есть") }
edible-nom-other = Ням.
edible-slurp = Хлюп. {$flavors}{ -edible-satiated(satiated: $satiated, verb: "пить") }
edible-slurp-other = Хлюп.
edible-swallow = Вы проглатываете { THE($food) }.{ -edible-satiated(satiated: $satiated, verb: "проглотить") }
edible-gulp = Бульк. {$flavors}
edible-gulp-other = Бульк.

edible-has-used-storage = Нельзя {$verb} { THE($food) }, пока внутри что-то лежит.

## Nouns

edible-noun-edible = съедобное
edible-noun-food = еда
edible-noun-drink = напиток
edible-noun-pill = таблетка

## Verbs

edible-verb-edible = употребить
edible-verb-food = есть
edible-verb-drink = пить
edible-verb-pill = проглотить

## Force feeding

edible-force-feed = {CAPITALIZE($user)} пытается заставить вас что-то {$verb}!
edible-force-feed-success = { GENDER($user) ->
        [male] {CAPITALIZE($user)} заставил вас что-то {$verb}!
        [female] {CAPITALIZE($user)} заставила вас что-то {$verb}!
       *[other] {CAPITALIZE($user)} заставил(а) вас что-то {$verb}!
    } {$flavors}{ -edible-satiated(satiated: $satiated, verb: $verb) }
edible-force-feed-success-user = Вы успешно кормите {$target}.
