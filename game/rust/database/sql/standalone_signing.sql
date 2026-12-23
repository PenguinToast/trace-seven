
  INSERT INTO choice_signing(id,secret)
    VALUES (true,uuid_send(gen_random_uuid()) || uuid_send(gen_random_uuid()))
    ON CONFLICT DO NOTHING;
