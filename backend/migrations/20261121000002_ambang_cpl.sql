-- M9 irisan B: ambang ketercapaian CPL per periode (nilai akhir mata kuliah minimal agar CPL dianggap tercapai).
-- Bawaan 55 = huruf C pada skala nilai. Diatur per periode di M2, bukan ditulis di kode.
ALTER TABLE periode
    ADD COLUMN ambang_cpl numeric(5,2) NOT NULL DEFAULT 55 CHECK (ambang_cpl BETWEEN 1 AND 100);
