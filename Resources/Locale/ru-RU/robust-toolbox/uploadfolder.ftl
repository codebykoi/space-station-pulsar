uploadfolder-command-description = Рекурсивно загружает папку из вашей папки UserData в contentDB сервера.
uploadfolder-command-help = uploadfolder [папка, которую нужно загрузить из userdata/UploadFolder]
uploadfolder-command-wrong-args = Неверное число аргументов!
uploadfolder-command-folder-not-found = Папка {$folder} не найдена!
uploadfolder-command-resource-upload-disabled = Загрузка сетевых ресурсов сейчас отключена. Проверьте CVars сервера.
uploadfolder-command-file-too-big = Файл {$filename} превышает текущий лимит размера! Он должен быть меньше {$sizeLimit} МБ. Пропускаем.
uploadfolder-command-success = { $fileCount ->
        [one] Загружен {$fileCount} файл
        [few] Загружено {$fileCount} файла
        [many] Загружено {$fileCount} файлов
       *[other] Загружено {$fileCount} файлов
    }
