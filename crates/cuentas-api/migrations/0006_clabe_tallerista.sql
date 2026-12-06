-- Cuenta bancaria destino de los cobros CoDi de cada tallerista.
--
-- Hasta ahora el dinero de un cobro CoDi iba a la cuenta Pey ligada a la única API key
-- global (`PEY_SECRET_ID`): no había dónde asignar la CLABE del DIF ni de nadie.
-- Con estas columnas la tallerista registra su CLABE, la API la registra en Pey
-- (`POST /bank-account`) y guarda el `bankAccountId` que Pey devuelve; ese id es el
-- que viaja en cada cobro (`bankAccountId` en `POST /codi/qr` y `/codi/pn`).
--
-- Una cuenta por tallerista, siempre leída junto con su fila al cobrar: por eso son
-- columnas de `talleristas` y no una tabla aparte (una tabla aparte solo añadiría
-- un join para un dato 1:1 que nunca se comparte entre talleristas).
--
-- La CLABE completa nunca se devuelve a la app: solo sus últimos 4 dígitos.
ALTER TABLE talleristas
	ADD COLUMN clabe TEXT,
	ADD COLUMN titular_cuenta TEXT,
	ADD COLUMN pey_bank_account_id TEXT,
	ADD COLUMN pey_bank_account_status TEXT,
	ADD COLUMN pey_bank_account_error TEXT;

-- La CLABE, cuando existe, tiene 18 dígitos (Banxico). El dígito verificador se
-- revisa en la API (`services/clabe.rs`); aquí solo se defiende el formato.
ALTER TABLE talleristas
	ADD CONSTRAINT talleristas_clabe_18 CHECK (clabe IS NULL OR clabe ~ '^[0-9]{18}$'),
	ADD CONSTRAINT talleristas_estado_cuenta CHECK (
		pey_bank_account_status IS NULL
		OR pey_bank_account_status IN ('PENDING', 'PROCESSING', 'ACTIVE', 'ERROR')
	);
