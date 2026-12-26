-- Выпуски Android (.apk): target android (universal, aarch64 или armv7) без подписи minisign.
ALTER TABLE app_releases DROP CONSTRAINT app_releases_target_check;
ALTER TABLE app_releases ADD CONSTRAINT app_releases_target_check
    CHECK (target IN ('darwin', 'windows', 'linux', 'streamdeck', 'android'));

ALTER TABLE app_releases DROP CONSTRAINT app_releases_streamdeck_pair;
ALTER TABLE app_releases ADD CONSTRAINT app_releases_streamdeck_pair
    CHECK (
        (target = 'streamdeck' AND arch = 'universal')
        OR (target = 'android' AND arch IN ('universal', 'aarch64', 'armv7'))
        OR (target NOT IN ('streamdeck', 'android') AND arch <> 'universal')
    );

ALTER TABLE app_releases DROP CONSTRAINT app_releases_signature_present;
ALTER TABLE app_releases ADD CONSTRAINT app_releases_signature_present
    CHECK (signature <> '' OR target IN ('streamdeck', 'android'));
