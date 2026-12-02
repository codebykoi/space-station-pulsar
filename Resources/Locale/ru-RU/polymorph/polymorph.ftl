polymorph-self-action-name = Полиморф ({CAPITALIZE($target)})
polymorph-self-action-description = Мгновенно превратите себя в {$target}.

polymorph-popup-generic = { GENDER($parent) ->
        [male] {CAPITALIZE($parent)} превратился в {$child}.
        [female] {CAPITALIZE($parent)} превратилась в {$child}.
       *[other] {CAPITALIZE($parent)} превратилось в {$child}.
    }
polymorph-revert-popup-generic = { GENDER($parent) ->
        [male] {CAPITALIZE($parent)} вернулся обратно в {$child}.
        [female] {CAPITALIZE($parent)} вернулась обратно в {$child}.
       *[other] {CAPITALIZE($parent)} вернулось обратно в {$child}.
    }

polymorph-paused-map-name = Карта хранения тел полиморфа
