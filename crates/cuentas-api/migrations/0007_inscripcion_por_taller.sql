-- Cada taller cobra su propia inscripción anual. Hasta ahora era una sola para todo el servidor
-- (`INSCRIPCION_ANUAL_MXN`, 125 MXN); los talleres que ya existen conservan ese monto.
-- 0 significa que el taller no cobra inscripción, y la app no la ofrece.
ALTER TABLE talleres
	ADD COLUMN inscripcion_mxn INTEGER NOT NULL DEFAULT 125,
	ADD CONSTRAINT talleres_inscripcion_mxn CHECK (inscripcion_mxn BETWEEN 0 AND 100000);
