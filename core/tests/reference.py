"""Regenerate the synthetic reference independently with Python and OpenSSL."""
from pathlib import Path
from base64 import b64encode
from hashlib import pbkdf2_hmac
from subprocess import check_output

iv = b'tu89geji340t89u2'
key = pbkdf2_hmac('sha1', b64encode(b'PlayerData')[:8], iv, 1000, 32)
for name, data in [('sample', '{"vault":{"name":"București"},"extra":[12345678901234567890]}'),
                   ('invalid', 'bad JSON'), ('other', '{"other":true}')]:
    encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                              '-iv', iv.hex()], input=data.encode())
    Path(__file__).with_name(name + '.b64').write_bytes(b64encode(encrypted))

for name, amount in [('caps', '8287.0'), ('edited', '42.0')]:
    data = ('{"vault":{"storage":{"resources":{"Nuka": ' + amount +
            ', "NukaColaQuantum":3},"bonus":{"Nuka":2}}},"extra":12345678901234567890}')
    encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                              '-iv', iv.hex()], input=data.encode())
    Path(__file__).with_name(name + '.b64').write_bytes(b64encode(encrypted))

for name, amounts in [
    ('resources', ('99.10', '119.53', '98.20', '12.00', '1.00', '0.00', '8287.00')),
    ('stocked', ('0.00', '245.75', '4.50', '3.00', '12.00', '42.00', '19.00')),
]:
    data = ('{"vault":{"storage":{"resources":{"Food":%s,"Energy":%s,"Water":%s,'
            '"StimPack":%s,"RadAway":%s,"NukaColaQuantum":%s,"Nuka":%s,'
            '"Other":12345678901234567890},"bonus":{"Food":99.10}}},'
            '"previousVResources":{"Nuka":8287.00}}' % amounts)
    encrypted = check_output(['openssl', 'enc', '-aes-256-cbc', '-K', key.hex(),
                              '-iv', iv.hex()], input=data.encode())
    Path(__file__).with_name(name + '.b64').write_bytes(b64encode(encrypted))
